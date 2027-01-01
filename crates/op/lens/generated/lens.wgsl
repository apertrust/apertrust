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
    @align(8) zero_0 : u32,
    @align(4) reserved_0 : u32,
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

struct Point_0
{
     p_0 : vec2<f32>,
     finite_0 : bool,
     far_0 : bool,
};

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
     rim_0 : vec4<f32>,
     rim_top_0 : vec4<f32>,
};

fn fits_0( a_0 : f32,  b_0 : f32) -> bool
{
    var _S5 : f32 = abs(b_0);
    var _S6 : bool;
    if((_S5 <= 1.0f))
    {
        _S6 = true;
    }
    else
    {
        _S6 = ((abs(a_0)) <= (3.4028234663852886e+38f / _S5));
    }
    return _S6;
}

fn sums_0( a_1 : f32,  b_1 : f32) -> bool
{
    return ((abs(a_1)) <= (3.4028234663852886e+38f - abs(b_1)));
}

fn squared_radius_0( p_1 : vec2<f32>,  m_0 : Modifier_0) -> f32
{
    var zero_1 : u32 = (bitcast<u32>((m_0.rim_0.w)));
    var _S7 : f32 = p_1.x;
    var _S8 : f32 = p_1.y;
    return (bitcast<f32>((((bitcast<u32>((_S7 * _S7))) | (zero_1))))) + (bitcast<f32>((((bitcast<u32>((_S8 * _S8))) | (zero_1)))));
}

fn TableThresholds_at_0( i_0 : u32) -> f32
{
    return table_0[u32(608) + i_0];
}

fn decision_0( s_0 : f32,  list_0 : i32,  m_1 : Modifier_0) -> i32
{
    var _S9 : bool = list_0 == i32(0);
    var top_0 : f32;
    if(_S9)
    {
        top_0 = m_1.rim_top_0.x;
    }
    else
    {
        if(list_0 == i32(1))
        {
            top_0 = m_1.rim_top_0.y;
        }
        else
        {
            top_0 = m_1.rim_top_0.z;
        }
    }
    if(!(s_0 <= top_0))
    {
        return i32(0);
    }
    var _S10 : u32;
    if(_S9)
    {
        _S10 = u32(0);
    }
    else
    {
        if(list_0 == i32(1))
        {
            _S10 = u32(m_1.rim_0.x);
        }
        else
        {
            _S10 = u32(m_1.rim_0.x + m_1.rim_0.y);
        }
    }
    if(_S9)
    {
        top_0 = m_1.rim_0.x;
    }
    else
    {
        if(list_0 == i32(1))
        {
            top_0 = m_1.rim_0.y;
        }
        else
        {
            top_0 = m_1.rim_0.z;
        }
    }
    var n_0 : u32 = u32(top_0);
    var lo_0 : u32 = u32(0);
    var hi_0 : u32 = n_0;
    var i_1 : i32 = i32(0);
    loop
    {
        var _S11 : bool;
        if((i_1 < i32(32)))
        {
            _S11 = (lo_0 < hi_0);
        }
        else
        {
            _S11 = false;
        }
        if(_S11)
        {
        }
        else
        {
            break;
        }
        var mid_0 : u32 = (lo_0 + hi_0) / u32(2);
        if(((TableThresholds_at_0(_S10 + mid_0)) <= s_0))
        {
            lo_0 = mid_0 + u32(1);
        }
        else
        {
            hi_0 = mid_0;
        }
        i_1 = i_1 + i32(1);
    }
    if((lo_0 % u32(2)) == u32(0))
    {
        i_1 = i32(1);
    }
    else
    {
        i_1 = i32(2);
    }
    return i_1;
}

struct Inverse_0
{
     rd_0 : f32,
     low_0 : vec4<f32>,
     high_0 : vec2<f32>,
};

fn guarded_0( p_2 : f32,  zero_2 : u32) -> f32
{
    return (bitcast<f32>((((bitcast<u32>((p_2))) | (zero_2)))));
}

fn upper_half_0( a_2 : f32) -> f32
{
    return (bitcast<f32>(((((bitcast<u32>((a_2))) + u32(2048)) & (u32(4294963200))))));
}

fn halves_0( a_3 : f32) -> vec2<f32>
{
    var high_1 : f32 = upper_half_0(a_3);
    return vec2<f32>(high_1, a_3 - high_1);
}

fn product_less_0( a_4 : f32,  b_2 : f32,  c_0 : f32,  zero_3 : u32) -> f32
{
    var x_0 : vec2<f32> = halves_0(a_4);
    var y_0 : vec2<f32> = halves_0(b_2);
    var _S12 : f32 = x_0.x;
    var _S13 : f32 = y_0.x;
    var _S14 : f32 = y_0.y;
    var _S15 : f32 = x_0.y;
    return guarded_0(guarded_0(guarded_0(guarded_0(_S12 * _S13, zero_3) - guarded_0(c_0, zero_3), zero_3) + guarded_0(_S12 * _S14, zero_3), zero_3) + guarded_0(_S15 * _S13, zero_3), zero_3) + guarded_0(_S15 * _S14, zero_3);
}

fn product_error_0( a_5 : f32,  b_3 : f32,  p_3 : f32,  zero_4 : u32) -> f32
{
    return product_less_0(a_5, b_3, p_3, zero_4);
}

fn poly3_c0_0( rd_1 : f32,  k_0 : vec4<f32>,  zero_5 : u32) -> f32
{
    var _S16 : f32 = k_0.x;
    var p_4 : f32 = rd_1 * rd_1;
    var q_0 : f32 = guarded_0(p_4 * rd_1, zero_5);
    return guarded_0(q_0 + (k_0.y - _S16) * rd_1, zero_5) + (product_error_0(_S16, rd_1, rd_1 * _S16, zero_5) + (product_error_0(rd_1, rd_1, p_4, zero_5) * rd_1 + product_error_0(p_4, rd_1, q_0, zero_5)));
}

fn inverse_of_0( model_0 : i32,  rd_2 : f32,  k_1 : vec4<f32>,  zero_6 : u32) -> Inverse_0
{
    var s_1 : Inverse_0;
    s_1.rd_0 = rd_2;
    s_1.high_0 = vec2<f32>(0.0f);
    var r2_0 : f32 = rd_2 * rd_2;
    if(model_0 == i32(1))
    {
        var _S17 : f32 = 3.0f * rd_2;
        s_1.low_0 = vec4<f32>(poly3_c0_0(rd_2, k_1, zero_6), fma(_S17, rd_2, k_1.y), _S17, 1.0f);
    }
    else
    {
        if(model_0 == i32(2))
        {
            var _S18 : f32 = k_1.y;
            var k2r2_0 : f32 = _S18 * r2_0;
            var _S19 : f32 = k_1.x;
            var _S20 : f32 = 3.0f * _S19;
            var _S21 : f32 = 10.0f * k2r2_0;
            s_1.low_0 = vec4<f32>(r2_0 * rd_2 * (_S19 + k2r2_0), 1.0f + r2_0 * (_S20 + 5.0f * k2r2_0), rd_2 * (_S20 + _S21), _S19 + _S21);
            s_1.high_0 = vec2<f32>(5.0f * _S18 * rd_2, _S18);
        }
        else
        {
            if(model_0 == i32(3))
            {
                var _S22 : f32 = k_1.w;
                var _S23 : f32 = k_1.x;
                var _S24 : f32 = k_1.y;
                var _S25 : f32 = k_1.z;
                var _S26 : f32 = 4.0f * _S23;
                var _S27 : f32 = 3.0f * _S24;
                s_1.low_0 = vec4<f32>(rd_2 * (_S22 - 1.0f) + r2_0 * (_S23 * r2_0 + _S24 * rd_2 + _S25), _S26 * r2_0 * rd_2 + _S27 * r2_0 + 2.0f * _S25 * rd_2 + _S22, 6.0f * _S23 * r2_0 + _S27 * rd_2 + _S25, _S26 * rd_2 + _S24);
                s_1.high_0 = vec2<f32>(_S23, 0.0f);
            }
            else
            {
                var _S28 : f32 = k_1.x;
                var _S29 : f32 = k_1.z;
                var _S30 : f32 = k_1.y;
                var _S31 : f32 = 3.0f * _S29;
                s_1.low_0 = vec4<f32>(rd_2 * (_S28 - 1.0f) + r2_0 * (_S29 * rd_2 + _S30), _S31 * r2_0 + 2.0f * _S30 * rd_2 + _S28, _S31 * rd_2 + _S30, _S29);
            }
        }
    }
    return s_1;
}

fn residual_0( s_2 : Inverse_0,  d_0 : f32) -> vec2<f32>
{
    var _S32 : f32 = s_2.low_0.y;
    var _S33 : f32 = s_2.low_0.z;
    var _S34 : f32 = s_2.low_0.w;
    var _S35 : f32 = s_2.high_0.x;
    var _S36 : f32 = s_2.high_0.y;
    return vec2<f32>(s_2.low_0.x + d_0 * (_S32 + d_0 * (_S33 + d_0 * (_S34 + d_0 * (_S35 + d_0 * _S36)))), _S32 + d_0 * (2.0f * _S33 + d_0 * (3.0f * _S34 + d_0 * (4.0f * _S35 + d_0 * (5.0f * _S36)))));
}

fn newton_0( s_3 : Inverse_0,  moves_0 : bool,  d_1 : ptr<function, f32>) -> bool
{
    (*d_1) = 0.0f;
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
        if(((abs(s_3.rd_0 + (*d_1))) > 1.0e+06f))
        {
            return false;
        }
        var r_1 : vec2<f32> = residual_0(s_3, (*d_1));
        var _S37 : f32 = r_1.x;
        var _S38 : f32 = abs(_S37);
        if((_S38 <= 9.9999997473787516e-06f))
        {
            return true;
        }
        if(step_0 == i32(6))
        {
            return moves_0;
        }
        var _S39 : f32 = r_1.y;
        if((_S38 > (1.0e+06f * abs(_S39))))
        {
            return false;
        }
        (*d_1) = (*d_1) - _S37 / _S39;
        step_0 = step_0 + i32(1);
    }
    return false;
}

fn invert_0( p_5 : vec2<f32>,  model_1 : i32,  k_2 : vec4<f32>,  positive_0 : bool,  list_1 : i32,  m_2 : Modifier_0) -> vec2<f32>
{
    var _S40 : f32 = p_5.x;
    var _S41 : bool;
    if(fits_0(_S40, _S40))
    {
        var _S42 : f32 = p_5.y;
        _S41 = fits_0(_S42, _S42);
    }
    else
    {
        _S41 = false;
    }
    if(_S41)
    {
        var _S43 : f32 = p_5.y;
        _S41 = sums_0(_S40 * _S40, _S43 * _S43);
    }
    else
    {
        _S41 = false;
    }
    if(!_S41)
    {
        return p_5;
    }
    var s_4 : f32 = squared_radius_0(p_5, m_2);
    var rd_3 : f32 = sqrt(s_4);
    if(rd_3 == 0.0f)
    {
        _S41 = true;
    }
    else
    {
        _S41 = (rd_3 > 1.0e+06f);
    }
    if(_S41)
    {
        return p_5;
    }
    var _S44 : i32 = decision_0(s_4, list_1, m_2);
    if(_S44 == i32(2))
    {
        return p_5;
    }
    var d_2 : f32;
    var _S45 : bool = newton_0(inverse_of_0(model_1, rd_3, k_2, (bitcast<u32>((m_2.rim_0.w)))), _S44 == i32(1), &(d_2));
    if(!_S45)
    {
        return p_5;
    }
    if(positive_0)
    {
        _S41 = (d_2 <= (- rd_3));
    }
    else
    {
        _S41 = (d_2 < (- rd_3));
    }
    if(_S41)
    {
        return p_5;
    }
    var t_0 : f32 = d_2 / rd_3;
    var _S46 : f32 = p_5.y;
    return vec2<f32>(fma(_S40, t_0, _S40), fma(_S46, t_0, _S46));
}

fn untca_poly3_0( q_1 : Point_0,  v_0 : f32,  c_1 : f32,  b_4 : f32,  list_2 : i32,  m_3 : Modifier_0) -> Point_0
{
    var _S47 : Point_0 = q_1;
    if(_S47.finite_0)
    {
        _S47.p_0 = invert_0(_S47.p_0, i32(4), vec4<f32>(v_0, c_1, b_4, 0.0f), true, list_2, m_3);
    }
    return _S47;
}

fn undistort_0( p_6 : vec2<f32>,  m_4 : Modifier_0) -> vec2<f32>
{
    var model_2 : f32 = m_4.maps_0.y;
    if(model_2 == 1.0f)
    {
        return invert_0(p_6, i32(1), m_4.distortion_0, false, i32(0), m_4);
    }
    if(model_2 == 2.0f)
    {
        return invert_0(p_6, i32(2), m_4.distortion_0, false, i32(0), m_4);
    }
    if(model_2 == 3.0f)
    {
        return invert_0(p_6, i32(3), m_4.distortion_0, false, i32(0), m_4);
    }
    return p_6;
}

fn reverse_0( m_5 : Modifier_0) -> bool
{
    return (m_5.mode_0.x) != 0.0f;
}

fn tca_poly3_0( q_2 : Point_0,  v_1 : f32,  c_2 : f32,  b_5 : f32,  roots_0 : bool) -> Point_0
{
    var _S48 : Point_0 = q_2;
    var p_7 : vec2<f32> = _S48.p_0;
    var ok_0 : bool;
    if(_S48.finite_0)
    {
        var _S49 : f32 = p_7.x;
        ok_0 = fits_0(_S49, _S49);
    }
    else
    {
        ok_0 = false;
    }
    if(ok_0)
    {
        var _S50 : f32 = p_7.y;
        ok_0 = fits_0(_S50, _S50);
    }
    else
    {
        ok_0 = false;
    }
    if(ok_0)
    {
        var _S51 : f32 = p_7.x;
        var _S52 : f32 = p_7.y;
        ok_0 = sums_0(_S51 * _S51, _S52 * _S52);
    }
    else
    {
        ok_0 = false;
    }
    var ru2_0 : f32;
    if(ok_0)
    {
        var _S53 : f32 = p_7.x;
        var _S54 : f32 = p_7.y;
        ru2_0 = _S53 * _S53 + _S54 * _S54;
    }
    else
    {
        ru2_0 = 0.0f;
    }
    if(ok_0)
    {
        ok_0 = fits_0(b_5, ru2_0);
    }
    else
    {
        ok_0 = false;
    }
    var poly2_0 : f32;
    if(roots_0)
    {
        poly2_0 = b_5 * ru2_0 + c_2 * sqrt(ru2_0) + v_1;
    }
    else
    {
        poly2_0 = b_5 * ru2_0 + v_1;
    }
    if(ok_0)
    {
        ok_0 = fits_0(p_7.x, poly2_0);
    }
    else
    {
        ok_0 = false;
    }
    if(ok_0)
    {
        ok_0 = fits_0(p_7.y, poly2_0);
    }
    else
    {
        ok_0 = false;
    }
    _S48.finite_0 = ok_0;
    var _S55 : vec2<f32>;
    if(ok_0)
    {
        _S55 = p_7 * vec2<f32>(poly2_0);
    }
    else
    {
        _S55 = vec2<f32>(0.0f);
    }
    _S48.p_0 = _S55;
    return _S48;
}

fn tca_1( q_3 : Point_0,  blue_0 : bool,  m_6 : Modifier_0) -> Point_0
{
    var _S56 : Point_0 = q_3;
    var model_3 : f32 = m_6.maps_0.z;
    var _S57 : bool;
    if(model_3 == 1.0f)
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
        if(_S56.finite_0)
        {
            _S57 = fits_0(_S56.p_0.x, k_3);
        }
        else
        {
            _S57 = false;
        }
        if(_S57)
        {
            _S57 = fits_0(_S56.p_0.y, k_3);
        }
        else
        {
            _S57 = false;
        }
        _S56.finite_0 = _S57;
        var _S58 : vec2<f32>;
        if(_S57)
        {
            _S58 = _S56.p_0 * vec2<f32>(k_3);
        }
        else
        {
            _S58 = vec2<f32>(0.0f);
        }
        _S56.p_0 = _S58;
        return _S56;
    }
    var _S59 : bool = model_3 == 2.0f;
    if(_S59)
    {
        _S57 = reverse_0(m_6);
    }
    else
    {
        _S57 = false;
    }
    var _S60 : Point_0;
    if(_S57)
    {
        if(blue_0)
        {
            _S60 = untca_poly3_0(_S56, m_6.tca_0.y, m_6.tca_0.w, m_6.tca_b_0.y, i32(2), m_6);
        }
        else
        {
            _S60 = untca_poly3_0(_S56, m_6.tca_0.x, m_6.tca_0.z, m_6.tca_b_0.x, i32(1), m_6);
        }
        return _S60;
    }
    if(_S59)
    {
        var _S61 : f32 = m_6.tca_0.z;
        if(_S61 == 0.0f)
        {
            _S57 = (m_6.tca_0.w) == 0.0f;
        }
        else
        {
            _S57 = false;
        }
        var roots_1 : bool = !_S57;
        if(blue_0)
        {
            _S60 = tca_poly3_0(_S56, m_6.tca_0.y, m_6.tca_0.w, m_6.tca_b_0.y, roots_1);
        }
        else
        {
            _S60 = tca_poly3_0(_S56, m_6.tca_0.x, _S61, m_6.tca_b_0.x, roots_1);
        }
        return _S60;
    }
    return _S56;
}

fn point_of_0( p_8 : vec2<f32>) -> Point_0
{
    var q_4 : Point_0;
    q_4.p_0 = p_8;
    q_4.finite_0 = true;
    q_4.far_0 = false;
    return q_4;
}

struct Reduced_0
{
     r_2 : f32,
     quadrant_0 : f32,
};

fn reduce_0( x_1 : f32) -> Reduced_0
{
    var k_4 : f32 = round(x_1 * 0.63661974668502808f);
    var _S62 : f32 = - k_4;
    var r_3 : f32 = fma(_S62, -4.37113882867379289e-08f, fma(_S62, 1.5707963705062866f, x_1));
    var r_4 : f32;
    if(r_3 == 0.0f)
    {
        r_4 = _S62 * -4.37113882867379289e-08f;
    }
    else
    {
        r_4 = r_3;
    }
    var o_0 : Reduced_0;
    o_0.r_2 = clamp(r_4, -1.0f, 1.0f);
    o_0.quadrant_0 = k_4 - 4.0f * floor(k_4 * 0.25f);
    return o_0;
}

fn sin_kernel_0( r_5 : f32) -> f32
{
    var z_0 : f32 = r_5 * r_5;
    return r_5 + r_5 * z_0 * (-0.1666666716337204f + z_0 * (0.0083333291113376617f + z_0 * (-0.00019839187734760344f + z_0 * 2.71691669695428573e-06f)));
}

fn cos_kernel_0( r_6 : f32) -> f32
{
    var z_1 : f32 = r_6 * r_6;
    return 1.0f - 0.5f * z_1 + z_1 * z_1 * (0.041666667908430099f + z_1 * (-0.0013888883404433727f + z_1 * (2.4799363018246368e-05f + z_1 * -2.71972936616293737e-07f)));
}

fn trig_tan_0( x_2 : f32) -> f32
{
    var o_1 : Reduced_0 = reduce_0(x_2);
    var s_5 : f32 = sin_kernel_0(o_1.r_2);
    var c_3 : f32 = cos_kernel_0(o_1.r_2);
    var odd_0 : bool;
    if((o_1.quadrant_0) == 1.0f)
    {
        odd_0 = true;
    }
    else
    {
        odd_0 = (o_1.quadrant_0) == 3.0f;
    }
    var _S63 : f32;
    if(odd_0)
    {
        _S63 = - c_3 / s_5;
    }
    else
    {
        _S63 = s_5 / c_3;
    }
    return _S63;
}

struct Unit_0
{
     v_2 : f32,
     quarter_0 : bool,
};

fn atan_unit_0( t_1 : f32) -> Unit_0
{
    var o_2 : Unit_0;
    var _S64 : bool = (t_1 > 0.41421356797218323f);
    o_2.quarter_0 = _S64;
    var u_0 : f32;
    if(_S64)
    {
        u_0 = (t_1 - 1.0f) / (t_1 + 1.0f);
    }
    else
    {
        u_0 = t_1;
    }
    var z_2 : f32 = u_0 * u_0;
    o_2.v_2 = u_0 + u_0 * z_2 * (-0.33333316445350647f + z_2 * (0.19998478889465332f + z_2 * (-0.14243628084659576f + z_2 * (0.10594276338815689f + z_2 * -0.060788571834564209f))));
    return o_2;
}

fn eighths_0( n_1 : i32,  sign_0 : f32,  v_3 : f32) -> f32
{
    var _S65 : bool = n_1 == i32(0);
    var hi_1 : f32;
    if(_S65)
    {
        hi_1 = 0.0f;
    }
    else
    {
        if(n_1 == i32(1))
        {
            hi_1 = 0.78539818525314331f;
        }
        else
        {
            if(n_1 == i32(2))
            {
                hi_1 = 1.5707963705062866f;
            }
            else
            {
                if(n_1 == i32(3))
                {
                    hi_1 = 2.3561944961547852f;
                }
                else
                {
                    hi_1 = 3.1415927410125732f;
                }
            }
        }
    }
    var lo_1 : f32;
    if(_S65)
    {
        lo_1 = 0.0f;
    }
    else
    {
        if(n_1 == i32(1))
        {
            lo_1 = -2.18556941433689644e-08f;
        }
        else
        {
            if(n_1 == i32(2))
            {
                lo_1 = -4.37113882867379289e-08f;
            }
            else
            {
                if(n_1 == i32(3))
                {
                    lo_1 = -5.9624403192515274e-09f;
                }
                else
                {
                    lo_1 = -8.74227765734758577e-08f;
                }
            }
        }
    }
    return hi_1 + sign_0 * v_3 + lo_1;
}

fn with_sign_of_0( v_4 : f32,  s_6 : f32) -> f32
{
    return (bitcast<f32>((((((bitcast<u32>((v_4))) & (u32(2147483647)))) | ((((bitcast<u32>((s_6))) & (u32(2147483648)))))))));
}

fn trig_atan_0( x_3 : f32) -> f32
{
    var a_6 : f32 = abs(x_3);
    var high_2 : bool = (a_6 > 1.0f);
    var _S66 : f32;
    if(high_2)
    {
        _S66 = 1.0f / a_6;
    }
    else
    {
        _S66 = a_6;
    }
    var o_3 : Unit_0 = atan_unit_0(_S66);
    var q_5 : i32;
    if(o_3.quarter_0)
    {
        q_5 = i32(1);
    }
    else
    {
        q_5 = i32(0);
    }
    if(high_2)
    {
        q_5 = i32(2) - q_5;
    }
    if(high_2)
    {
        _S66 = -1.0f;
    }
    else
    {
        _S66 = 1.0f;
    }
    return with_sign_of_0(eighths_0(q_5, _S66, o_3.v_2), x_3);
}

fn trig_sincos_0( x_4 : f32) -> vec2<f32>
{
    var o_4 : Reduced_0 = reduce_0(x_4);
    var s_7 : f32 = sin_kernel_0(o_4.r_2);
    var c_4 : f32 = cos_kernel_0(o_4.r_2);
    var _S67 : bool = (o_4.quadrant_0) == 0.0f;
    var sine_0 : f32;
    if(_S67)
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
    if(_S67)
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

fn trig_cos_0( x_5 : f32) -> f32
{
    return trig_sincos_0(x_5).y;
}

fn trig_sin_0( x_6 : f32) -> f32
{
    return trig_sincos_0(x_6).x;
}

fn trig_atan2_0( y_1 : f32,  x_7 : f32) -> f32
{
    var ax_0 : f32 = abs(x_7);
    var ay_0 : f32 = abs(y_1);
    var _S68 : f32 = max(ax_0, ay_0);
    var t_2 : f32;
    if((_S68 > 0.0f))
    {
        t_2 = min(ax_0, ay_0) / _S68;
    }
    else
    {
        t_2 = 0.0f;
    }
    var o_5 : Unit_0 = atan_unit_0(t_2);
    var swap_0 : bool = (ay_0 > ax_0);
    var left_0 : bool = (x_7 < 0.0f);
    var q_6 : i32;
    if(o_5.quarter_0)
    {
        q_6 = i32(1);
    }
    else
    {
        q_6 = i32(0);
    }
    var n_2 : i32;
    if(swap_0)
    {
        if(left_0)
        {
            q_6 = i32(2) + q_6;
        }
        else
        {
            q_6 = i32(2) - q_6;
        }
        n_2 = q_6;
    }
    else
    {
        if(left_0)
        {
            q_6 = i32(4) - q_6;
        }
        n_2 = q_6;
    }
    var sign_1 : f32;
    if(swap_0 != left_0)
    {
        sign_1 = -1.0f;
    }
    else
    {
        sign_1 = 1.0f;
    }
    return with_sign_of_0(eighths_0(n_2, sign_1, o_5.v_2), y_1);
}

fn angle_0( y_2 : f32,  x_8 : f32) -> f32
{
    return trig_atan2_0(y_2, x_8);
}

fn erect_direction_0( p_9 : vec2<f32>,  id_0 : f32) -> vec3<f32>
{
    var a_7 : vec2<f32> = trig_sincos_0(p_9.y * id_0);
    var phi_0 : vec2<f32> = trig_sincos_0(p_9.x * id_0);
    var _S69 : f32 = a_7.y;
    return vec3<f32>(_S69 * phi_0.x, a_7.x, _S69 * phi_0.y);
}

fn exact_above_0( a_8 : f32,  b_6 : f32,  limit_0 : f32,  zero_7 : u32) -> bool
{
    var q_7 : f32 = a_8 * b_6;
    var e_0 : f32 = product_error_0(a_8, b_6, q_7, zero_7);
    var _S70 : bool;
    if((q_7 > limit_0))
    {
        _S70 = true;
    }
    else
    {
        if(q_7 == limit_0)
        {
            _S70 = (e_0 > 0.0f);
        }
        else
        {
            _S70 = false;
        }
    }
    return _S70;
}

fn to_erect_0( sin_theta_0 : f32,  cos_theta_0 : f32,  p_10 : vec2<f32>,  r_7 : f32,  d_3 : f32) -> vec2<f32>
{
    if(r_7 == 0.0f)
    {
        return vec2<f32>(0.0f);
    }
    var vy_0 : f32 = sin_theta_0 * p_10.x / r_7;
    return vec2<f32>(d_3 * angle_0(vy_0, cos_theta_0), d_3 * trig_atan_0(sin_theta_0 * p_10.y / r_7 / sqrt(cos_theta_0 * cos_theta_0 + vy_0 * vy_0)));
}

fn trig_asin_0( x_9 : f32) -> f32
{
    var _S71 : f32 = min(abs(x_9), 1.0f);
    var high_3 : bool = (_S71 > 0.5f);
    var z_3 : f32;
    if(high_3)
    {
        z_3 = 0.5f * (1.0f - _S71);
    }
    else
    {
        z_3 = _S71 * _S71;
    }
    var s_8 : f32;
    if(high_3)
    {
        s_8 = sqrt(z_3);
    }
    else
    {
        s_8 = _S71;
    }
    var p_11 : f32 = s_8 + s_8 * z_3 * (0.16666659712791443f + z_3 * (0.075005106627941132f + z_3 * (0.044515721499919891f + z_3 * (0.031817615032196045f + z_3 * (0.014402598142623901f + z_3 * 0.037565212696790695f)))));
    var r_8 : f32;
    if(high_3)
    {
        r_8 = 1.5707963705062866f - 2.0f * p_11 + -4.37113882867379289e-08f;
    }
    else
    {
        r_8 = p_11;
    }
    return with_sign_of_0(r_8, x_9);
}

fn project_0( kind_0 : i32,  q_8 : Point_0,  d_4 : f32,  id_1 : f32,  zero_8 : u32) -> Point_0
{
    var _S72 : Point_0 = q_8;
    var x_10 : f32 = _S72.p_0.x;
    var y_3 : f32 = _S72.p_0.y;
    var _S73 : vec2<f32> = _S72.p_0;
    var o_6 : vec2<f32>;
    var _S74 : bool;
    var s_9 : f32;
    switch(kind_0)
    {
    case i32(1):
        {
            var theta_0 : f32 = sqrt(x_10 * x_10 + y_3 * y_3) * id_1;
            if((theta_0 >= 1.5707963705062866f))
            {
                var _S75 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f) * _S72.p_0;
                _S72.far_0 = true;
                o_6 = _S75;
            }
            else
            {
                if(theta_0 != 0.0f)
                {
                    o_6 = vec2<f32>((trig_tan_0(theta_0) / theta_0)) * _S72.p_0;
                }
                else
                {
                    o_6 = _S73;
                }
            }
        }
    case i32(4):
        {
            var r_9 : f32 = sqrt(x_10 * x_10 + y_3 * y_3) * id_1;
            if(r_9 == 0.0f)
            {
                s_9 = 1.0f;
            }
            else
            {
                s_9 = trig_atan_0(r_9) / r_9;
            }
            o_6 = vec2<f32>(s_9) * _S72.p_0;
        }
    case i32(2):
        {
            var xs_0 : f32 = x_10 * id_1;
            o_6 = vec2<f32>(d_4 * trig_tan_0(xs_0), y_3 / trig_cos_0(xs_0));
        }
    case i32(7):
        {
            var xs_1 : f32 = d_4 * trig_atan_0(x_10 * id_1);
            o_6 = vec2<f32>(xs_1, y_3 * trig_cos_0(xs_1 * id_1));
        }
    case i32(8), i32(11):
        {
            var r_10 : f32 = sqrt(x_10 * x_10 + y_3 * y_3);
            var theta_1 : f32 = r_10 * id_1;
            if(theta_1 == 0.0f)
            {
                s_9 = id_1;
            }
            else
            {
                s_9 = trig_sin_0(theta_1) / r_10;
            }
            var vx_0 : f32 = trig_cos_0(theta_1);
            var vy_1 : f32 = s_9 * x_10;
            var n_3 : f32 = sqrt(vx_0 * vx_0 + vy_1 * vy_1);
            var along_0 : f32 = d_4 * angle_0(vy_1, vx_0);
            if(kind_0 == i32(8))
            {
                o_6 = vec2<f32>(along_0, d_4 * s_9 * y_3 / n_3);
            }
            else
            {
                o_6 = vec2<f32>(along_0, d_4 * trig_atan_0(s_9 * y_3 / n_3));
            }
        }
    case i32(5):
        {
            var phi_1 : f32 = x_10 * id_1;
            var s_10 : f32 = d_4 * trig_sin_0(phi_1);
            var r_11 : f32 = sqrt(s_10 * s_10 + y_3 * y_3);
            if(r_11 == 0.0f)
            {
                s_9 = 0.0f;
            }
            else
            {
                s_9 = d_4 * angle_0(r_11, d_4 * trig_cos_0(phi_1)) / r_11;
            }
            o_6 = vec2<f32>(s_9 * s_10, s_9 * y_3);
        }
    case i32(3):
        {
            var phi_2 : f32 = x_10 * id_1;
            o_6 = vec2<f32>(d_4 * trig_tan_0(phi_2), d_4 * trig_tan_0(y_3 * id_1) / trig_cos_0(phi_2));
        }
    case i32(10):
        {
            o_6 = vec2<f32>(d_4 * angle_0(x_10, d_4), d_4 * angle_0(y_3, sqrt(d_4 * d_4 + x_10 * x_10)));
        }
    case i32(6):
        {
            var v_5 : vec3<f32> = erect_direction_0(_S72.p_0, id_1);
            var _S76 : f32 = v_5.x;
            var _S77 : f32 = v_5.y;
            var r_12 : f32 = sqrt(_S76 * _S76 + _S77 * _S77);
            if(r_12 == 0.0f)
            {
                o_6 = vec2<f32>(0.0f);
            }
            else
            {
                o_6 = vec2<f32>((d_4 * angle_0(r_12, v_5.z) / r_12)) * v_5.xy;
            }
        }
    case i32(9):
        {
            o_6 = vec2<f32>(x_10, d_4 * trig_tan_0(y_3 * id_1));
        }
    case i32(12):
        {
            o_6 = vec2<f32>(x_10, d_4 * trig_atan_0(y_3 * id_1));
        }
    case i32(13):
        {
            var r_13 : f32 = sqrt(x_10 * x_10 + y_3 * y_3);
            var _S78 : bool = (r_13 < d_4);
            if(_S78)
            {
                _S74 = exact_above_0(r_13, id_1, 1.0f, zero_8);
            }
            else
            {
                _S74 = false;
            }
            _S72.finite_0 = !_S74;
            var c_5 : f32;
            if(_S78)
            {
                var _S79 : f32 = min(r_13 * id_1, 1.0f);
                var _S80 : f32 = sqrt((1.0f - _S79) * (1.0f + _S79));
                s_9 = _S79;
                c_5 = _S80;
            }
            else
            {
                s_9 = 1.0f;
                c_5 = 6.12323426292583927e-17f;
            }
            o_6 = to_erect_0(s_9, c_5, _S72.p_0, r_13, d_4);
        }
    case i32(14):
        {
            o_6 = vec2<f32>(d_4) * erect_direction_0(_S72.p_0, id_1).xy;
        }
    case i32(15):
        {
            var xs_2 : f32 = x_10 * id_1;
            var ys_0 : f32 = y_3 * id_1;
            var rh_0 : f32 = sqrt(xs_2 * xs_2 + ys_0 * ys_0);
            if((rh_0 < 1.00000001335143196e-10f))
            {
                const _S81 : vec2<f32> = vec2<f32>(0.0f, 1.5999999791857664e+16f);
                _S72.far_0 = true;
                o_6 = _S81;
                break;
            }
            var latitude_0 : f32 = trig_asin_0(clamp(4.0f * ys_0 / (4.0f + rh_0 * rh_0), -1.0f, 1.0f)) * d_4;
            var cosc_0 : f32 = (2.0f - rh_0) * (2.0f + rh_0);
            if(cosc_0 != 0.0f)
            {
                _S74 = true;
            }
            else
            {
                _S74 = ((abs(xs_2)) >= 1.00000001335143196e-10f);
            }
            if(_S74)
            {
                o_6 = vec2<f32>(angle_0(4.0f * xs_2, cosc_0) * d_4, latitude_0);
            }
            else
            {
                var _S82 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f, latitude_0);
                _S72.far_0 = true;
                o_6 = _S82;
            }
        }
    case i32(16):
        {
            var lon_0 : f32 = x_10 * id_1;
            var lat_0 : f32 = y_3 * id_1;
            var cosphi_0 : f32 = trig_cos_0(lat_0);
            var below_0 : f32 = fma(cosphi_0, trig_cos_0(lon_0), 1.0f);
            var _S83 : bool = below_0 != 0.0f;
            _S72.finite_0 = _S83;
            if(_S83)
            {
                s_9 = d_4 * 2.0f / below_0;
            }
            else
            {
                s_9 = 0.0f;
            }
            o_6 = vec2<f32>(s_9 * cosphi_0 * trig_sin_0(lon_0), s_9 * trig_sin_0(lat_0));
        }
    case i32(17):
        {
            var r_14 : f32 = sqrt(x_10 * x_10 + y_3 * y_3);
            var _S84 : bool = (r_14 < (d_4 * 2.0f));
            if(_S84)
            {
                _S74 = exact_above_0(r_14, id_1, 2.0f, zero_8);
            }
            else
            {
                _S74 = false;
            }
            _S72.finite_0 = !_S74;
            if(_S84)
            {
                var _S85 : f32 = min(r_14 * id_1 * 0.5f, 1.0f);
                var c2_0 : f32 = sqrt((1.0f - _S85) * (1.0f + _S85));
                var c_6 : f32 = 1.0f - 2.0f * _S85 * _S85;
                var vy_2 : f32 = x_10 * id_1 * c2_0;
                o_6 = vec2<f32>(d_4 * angle_0(vy_2, c_6), d_4 * trig_atan_0(y_3 * id_1 * c2_0 / sqrt(c_6 * c_6 + vy_2 * vy_2)));
            }
            else
            {
                o_6 = to_erect_0(1.0f, 6.12323426292583927e-17f, _S72.p_0, r_14, d_4);
            }
        }
    case i32(18):
        {
            var lambda_0 : f32 = x_10 / d_4;
            var phi_3 : f32 = y_3 / d_4;
            var _S86 : f32 = 0.5f * phi_3;
            var _S87 : f32 = 0.5f * lambda_0;
            var cc_0 : f32 = trig_cos_0(_S86) * trig_cos_0(_S87);
            var ss_0 : f32 = trig_sin_0(_S86) * trig_sin_0(_S87);
            var sum_0 : f32 = 2.0f * (cc_0 * cc_0 + ss_0 * ss_0);
            if((sum_0 < 1.00000001335143196e-10f))
            {
                var _S88 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f);
                _S72.far_0 = true;
                o_6 = _S88;
            }
            else
            {
                var _S89 : f32 = d_4 * sqrt(2.0f / sum_0);
                o_6 = vec2<f32>(_S89 * trig_cos_0(phi_3) * trig_sin_0(lambda_0), _S89 * trig_sin_0(phi_3));
            }
        }
    case i32(19):
        {
            var r_15 : f32 = sqrt(x_10 * x_10 + y_3 * y_3);
            var rho_0 : f32 = r_15 * id_1;
            if((rho_0 < -1.4700000286102295f))
            {
                _S74 = true;
            }
            else
            {
                _S74 = (rho_0 > 1.4700000286102295f);
            }
            if(_S74)
            {
                var _S90 : vec2<f32> = vec2<f32>(1.5999999791857664e+16f);
                _S72.far_0 = true;
                o_6 = _S90;
                break;
            }
            var theta_2 : f32 = angle_0(rho_0, sqrt((1.4700000286102295f - rho_0) * (1.4700000286102295f + rho_0))) / 0.71299999952316284f;
            o_6 = to_erect_0(trig_sin_0(theta_2), trig_cos_0(theta_2), _S72.p_0, r_15, d_4);
        }
    case i32(20):
        {
            var v_6 : vec3<f32> = erect_direction_0(_S72.p_0, id_1);
            var _S91 : f32 = v_6.x;
            var _S92 : f32 = v_6.y;
            var h_0 : f32 = sqrt(_S91 * _S91 + _S92 * _S92);
            var rho_1 : f32 = 1.4700000286102295f * d_4 * trig_sin_0(angle_0(h_0, v_6.z) * 0.71299999952316284f);
            if(h_0 == 0.0f)
            {
                o_6 = vec2<f32>(rho_1, 0.0f);
            }
            else
            {
                o_6 = vec2<f32>((rho_1 / h_0)) * v_6.xy;
            }
        }
    default :
        {
            o_6 = _S73;
        }
    }
    if(_S72.finite_0)
    {
    }
    else
    {
        o_6 = vec2<f32>(0.0f);
    }
    _S72.p_0 = o_6;
    return _S72;
}

fn projections_0( q_9 : Point_0,  m_7 : Modifier_0) -> Point_0
{
    var _S93 : Point_0 = q_9;
    var first_0 : i32 = i32(m_7.projection_0.x);
    var second_0 : i32 = i32(m_7.projection_0.y);
    if(first_0 != i32(0))
    {
        _S93 = project_0(first_0, _S93, m_7.projection_0.z, m_7.projection_0.w, (bitcast<u32>((m_7.rim_0.w))));
    }
    var constant_0 : bool;
    if(_S93.far_0)
    {
        if(first_0 == i32(19))
        {
            constant_0 = true;
        }
        else
        {
            if(first_0 == i32(15))
            {
                constant_0 = (_S93.p_0.x) == 0.0f;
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
    var _S94 : bool = second_0 != i32(0);
    if(_S94)
    {
    }
    else
    {
        constant_0 = false;
    }
    if(constant_0)
    {
        _S93.finite_0 = (m_7.stand_in_0.z) != 0.0f;
        _S93.far_0 = false;
        _S93.p_0 = m_7.stand_in_0.xy;
    }
    else
    {
        if(_S94)
        {
            constant_0 = _S93.finite_0;
        }
        else
        {
            constant_0 = false;
        }
        if(constant_0)
        {
            constant_0 = !_S93.far_0;
        }
        else
        {
            constant_0 = false;
        }
        if(constant_0)
        {
            _S93 = project_0(second_0, _S93, m_7.projection_0.z, m_7.projection_0.w, (bitcast<u32>((m_7.rim_0.w))));
        }
    }
    return _S93;
}

fn coordinates_0( point_0 : vec2<f32>,  m_8 : Modifier_0) -> Point_0
{
    var ok_1 : bool;
    var p_12 : vec2<f32>;
    if(reverse_0(m_8))
    {
        var q_10 : Point_0 = projections_0(point_of_0(undistort_0(point_0, m_8)), m_8);
        var s_11 : f32 = m_8.maps_0.x;
        if(q_10.finite_0)
        {
            ok_1 = fits_0(q_10.p_0.x, s_11);
        }
        else
        {
            ok_1 = false;
        }
        if(ok_1)
        {
            ok_1 = fits_0(q_10.p_0.y, s_11);
        }
        else
        {
            ok_1 = false;
        }
        q_10.finite_0 = ok_1;
        if(ok_1)
        {
            p_12 = q_10.p_0 * vec2<f32>(s_11);
        }
        else
        {
            p_12 = vec2<f32>(0.0f);
        }
        q_10.p_0 = p_12;
        return q_10;
    }
    var q_11 : Point_0 = projections_0(point_of_0(point_0 * vec2<f32>(m_8.maps_0.x)), m_8);
    var p_13 : vec2<f32> = q_11.p_0;
    var model_4 : f32 = m_8.maps_0.y;
    if(q_11.finite_0)
    {
        var _S95 : f32 = p_13.x;
        ok_1 = fits_0(_S95, _S95);
    }
    else
    {
        ok_1 = false;
    }
    if(ok_1)
    {
        var _S96 : f32 = p_13.y;
        ok_1 = fits_0(_S96, _S96);
    }
    else
    {
        ok_1 = false;
    }
    if(ok_1)
    {
        var _S97 : f32 = p_13.x;
        var _S98 : f32 = p_13.y;
        ok_1 = sums_0(_S97 * _S97, _S98 * _S98);
    }
    else
    {
        ok_1 = false;
    }
    var ru2_1 : f32;
    if(ok_1)
    {
        var _S99 : f32 = p_13.x;
        var _S100 : f32 = p_13.y;
        ru2_1 = _S99 * _S99 + _S100 * _S100;
    }
    else
    {
        ru2_1 = 0.0f;
    }
    if(model_4 == 1.0f)
    {
        if(ok_1)
        {
            ok_1 = fits_0(m_8.distortion_0.x, ru2_1);
        }
        else
        {
            ok_1 = false;
        }
        var poly2_1 : f32 = m_8.distortion_0.y + m_8.distortion_0.x * ru2_1;
        if(ok_1)
        {
            ok_1 = fits_0(p_13.x, poly2_1);
        }
        else
        {
            ok_1 = false;
        }
        if(ok_1)
        {
            ok_1 = fits_0(p_13.y, poly2_1);
        }
        else
        {
            ok_1 = false;
        }
        p_12 = p_13 * vec2<f32>(poly2_1);
    }
    else
    {
        if(model_4 == 2.0f)
        {
            if(ok_1)
            {
                ok_1 = fits_0(m_8.distortion_0.x, ru2_1);
            }
            else
            {
                ok_1 = false;
            }
            if(ok_1)
            {
                ok_1 = fits_0(m_8.distortion_0.y * ru2_1, ru2_1);
            }
            else
            {
                ok_1 = false;
            }
            if(ok_1)
            {
                ok_1 = fits_0(m_8.distortion_0.y, ru2_1);
            }
            else
            {
                ok_1 = false;
            }
            var poly4_0 : f32 = 1.0f + (m_8.distortion_0.x * ru2_1 + m_8.distortion_0.y * ru2_1 * ru2_1);
            if(ok_1)
            {
                ok_1 = fits_0(p_13.x, poly4_0);
            }
            else
            {
                ok_1 = false;
            }
            if(ok_1)
            {
                ok_1 = fits_0(p_13.y, poly4_0);
            }
            else
            {
                ok_1 = false;
            }
            p_12 = p_13 * vec2<f32>(poly4_0);
        }
        else
        {
            if(model_4 == 3.0f)
            {
                var r_16 : f32 = sqrt(ru2_1);
                if(ok_1)
                {
                    ok_1 = fits_0(m_8.distortion_0.x, ru2_1);
                }
                else
                {
                    ok_1 = false;
                }
                if(ok_1)
                {
                    ok_1 = fits_0(m_8.distortion_0.x * ru2_1, r_16);
                }
                else
                {
                    ok_1 = false;
                }
                if(ok_1)
                {
                    ok_1 = fits_0(m_8.distortion_0.y, ru2_1);
                }
                else
                {
                    ok_1 = false;
                }
                var poly3_0 : f32 = m_8.distortion_0.x * ru2_1 * r_16 + m_8.distortion_0.y * ru2_1 + m_8.distortion_0.z * r_16 + m_8.distortion_0.w;
                if(ok_1)
                {
                    ok_1 = fits_0(p_13.x, poly3_0);
                }
                else
                {
                    ok_1 = false;
                }
                if(ok_1)
                {
                    ok_1 = fits_0(p_13.y, poly3_0);
                }
                else
                {
                    ok_1 = false;
                }
                p_12 = p_13 * vec2<f32>(poly3_0);
            }
            else
            {
                p_12 = p_13;
            }
        }
    }
    q_11.finite_0 = ok_1;
    if(ok_1)
    {
    }
    else
    {
        p_12 = vec2<f32>(0.0f);
    }
    q_11.p_0 = p_12;
    return q_11;
}

fn _d_abs_0( dpx_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S101 : DiffPair_float_0 = DiffPair_float_0( abs(dpx_1.primal_0), select(select(-1.0f, 0.0f, (dpx_1.primal_0) == 0.0f), 1.0f, ((dpx_1.primal_0) > 0.0f)) * dpx_1.differential_0 );
    return _S101;
}

struct DiffPair_vectorx3Cfloatx2C2x3E_0
{
     primal_0 : vec2<f32>,
     differential_0 : vec2<f32>,
};

fn _d_clamp_vector_0( dpx_2 : DiffPair_vectorx3Cfloatx2C2x3E_0,  dpy_0 : DiffPair_vectorx3Cfloatx2C2x3E_0,  dpz_0 : DiffPair_vectorx3Cfloatx2C2x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S102 : DiffPair_float_0 = DiffPair_float_0( dpx_2.primal_0[i32(0)], dpx_2.differential_0[i32(0)] );
    var _S103 : DiffPair_float_0 = DiffPair_float_0( dpy_0.primal_0[i32(0)], dpy_0.differential_0[i32(0)] );
    var _S104 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(0)], dpz_0.differential_0[i32(0)] );
    var dp_elem_0 : DiffPair_float_0 = _d_clamp_0(_S102, _S103, _S104);
    var result_0 : vec2<f32>;
    result_0[i32(0)] = dp_elem_0.primal_0;
    var d_result_0 : vec2<f32>;
    d_result_0[i32(0)] = dp_elem_0.differential_0;
    var _S105 : DiffPair_float_0 = DiffPair_float_0( dpx_2.primal_0[i32(1)], dpx_2.differential_0[i32(1)] );
    var _S106 : DiffPair_float_0 = DiffPair_float_0( dpy_0.primal_0[i32(1)], dpy_0.differential_0[i32(1)] );
    var _S107 : DiffPair_float_0 = DiffPair_float_0( dpz_0.primal_0[i32(1)], dpz_0.differential_0[i32(1)] );
    var dp_elem_1 : DiffPair_float_0 = _d_clamp_0(_S105, _S106, _S107);
    result_0[i32(1)] = dp_elem_1.primal_0;
    d_result_0[i32(1)] = dp_elem_1.differential_0;
    var _S108 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( result_0, d_result_0 );
    return _S108;
}

fn _d_max_0( dpx_3 : DiffPair_float_0,  dpy_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S109 : f32 = max(dpx_3.primal_0, dpy_1.primal_0);
    var _S110 : f32;
    if(((dpx_3.primal_0) > (dpy_1.primal_0)))
    {
        _S110 = dpx_3.differential_0;
    }
    else
    {
        if(((dpx_3.primal_0) < (dpy_1.primal_0)))
        {
            _S110 = dpy_1.differential_0;
        }
        else
        {
            _S110 = 0.5f * (dpx_3.differential_0 + dpy_1.differential_0);
        }
    }
    var _S111 : DiffPair_float_0 = DiffPair_float_0( _S109, _S110 );
    return _S111;
}

fn square_residual_0( a_9 : f32,  b_7 : f32,  h_1 : f32,  zero_9 : u32) -> f32
{
    var x_11 : vec2<f32> = halves_0(a_9);
    var y_4 : vec2<f32> = halves_0(b_7);
    var z_4 : vec2<f32> = halves_0(h_1);
    var _S112 : f32 = x_11.x;
    var _S113 : f32 = z_4.x;
    var _S114 : f32 = y_4.x;
    var _S115 : f32 = x_11.y;
    var _S116 : f32 = z_4.y;
    var _S117 : f32 = y_4.y;
    return guarded_0(guarded_0(guarded_0(guarded_0(guarded_0(_S112 * _S112, zero_9) - guarded_0(_S113 * _S113, zero_9), zero_9) + guarded_0(_S114 * _S114, zero_9), zero_9) + guarded_0(guarded_0(_S112 * (_S115 + _S115), zero_9) - guarded_0(_S113 * (_S116 + _S116), zero_9), zero_9), zero_9) + guarded_0(_S114 * (_S117 + _S117), zero_9), zero_9) + guarded_0(guarded_0(guarded_0(_S115 * _S115, zero_9) - guarded_0(_S116 * _S116, zero_9), zero_9) + guarded_0(_S117 * _S117, zero_9), zero_9);
}

fn hypot_refined_0( x_12 : f32,  y_5 : f32,  zero_10 : u32) -> f32
{
    var ax_1 : f32 = abs(x_12);
    var ay_1 : f32 = abs(y_5);
    var _S118 : f32 = max(ax_1, ay_1);
    var _S119 : f32 = min(ax_1, ay_1);
    if(_S118 == 0.0f)
    {
        return 0.0f;
    }
    var h_2 : f32 = sqrt(_S118 * _S118 + _S119 * _S119);
    return fma(square_residual_0(_S118, _S119, h_2, zero_10), 0.5f / h_2, h_2);
}

fn vignette_spline_0( radius_0 : f32) -> f32
{
    if((radius_0 >= 1.0f))
    {
        return table_0[u32(607)];
    }
    var r_17 : f32 = radius_0 * 511.0f;
    var _S120 : u32 = u32(96) + u32(r_17);
    var p0_0 : f32 = table_0[_S120];
    return fma(table_0[_S120 + u32(1)] - p0_0, r_17 - trunc(r_17), p0_0);
}

struct Segment_0
{
     start_0 : u32,
     inside_0 : bool,
};

fn segment_0( xs_3 : u32,  n_4 : u32,  x_13 : f32) -> Segment_0
{
    var s_12 : Segment_0;
    s_12.start_0 = u32(0);
    s_12.inside_0 = false;
    if((x_13 < table_0[xs_3]))
    {
        return s_12;
    }
    s_12.start_0 = n_4 - u32(1);
    var i_2 : u32 = u32(1);
    loop
    {
        if((i_2 < n_4))
        {
        }
        else
        {
            break;
        }
        var _S121 : u32 = xs_3 + i_2;
        var x0_0 : f32 = table_0[_S121 - u32(1)];
        var x1_0 : f32 = table_0[_S121];
        var _S122 : bool;
        if((x_13 >= x0_0))
        {
            _S122 = (x_13 <= x1_0);
        }
        else
        {
            _S122 = false;
        }
        if(_S122)
        {
            s_12.start_0 = i_2 - u32(1);
            s_12.inside_0 = x1_0 != x0_0;
            break;
        }
        i_2 = i_2 + u32(1);
    }
    return s_12;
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
    var i_3 : u32 = at_1 % u32(16);
    var element_0 : u32 = tangent_row_0 * u32(4) + i_3 / u32(4);
    var lane_0 : u32 = i_3 % u32(4);
    return vec4<f32>(params_0.lens_0.tangents_0[element_0][lane_0], params_0.lens_0.tangents_0[u32(20) + element_0][lane_0], params_0.lens_0.tangents_0[u32(40) + element_0][lane_0], params_0.lens_0.tangents_0[u32(60) + element_0][lane_0]);
}

struct DiffPair_vectorx3Cfloatx2C4x3E_0
{
     primal_0 : vec4<f32>,
     differential_0 : vec4<f32>,
};

fn entry_forward_0( at_2 : u32,  slots_1 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S123 : DiffPair_float_0 = DiffPair_float_0( table_0[at_2], dot(tangent_0(at_2), slots_1.differential_0) );
    return _S123;
}

fn fused_0( a_10 : f32,  b_8 : f32,  c_7 : f32) -> f32
{
    return fma(a_10, b_8, c_7);
}

fn fused_forward_0( a_11 : DiffPair_float_0,  b_9 : DiffPair_float_0,  c_8 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S124 : DiffPair_float_0 = DiffPair_float_0( fma(a_11.primal_0, b_9.primal_0, c_8.primal_0), a_11.differential_0 * b_9.primal_0 + a_11.primal_0 * b_9.differential_0 + c_8.differential_0 );
    return _S124;
}

fn spline_0( xs_4 : u32,  ys_1 : u32,  n_5 : u32,  x_14 : f32,  slots_2 : vec4<f32>) -> f32
{
    var _S125 : u32 = xs_4 * u32(16);
    var s_13 : Segment_0 = segment_0(_S125, n_5, x_14);
    var next_0 : u32;
    if(s_13.inside_0)
    {
        next_0 = s_13.start_0 + u32(1);
    }
    else
    {
        next_0 = s_13.start_0;
    }
    var x0_1 : f32 = entry_0(_S125 + s_13.start_0, slots_2);
    var x1_1 : f32 = entry_0(_S125 + next_0, slots_2);
    var _S126 : u32 = ys_1 * u32(16);
    var y0_0 : f32 = entry_0(_S126 + s_13.start_0, slots_2);
    var y1_0 : f32 = entry_0(_S126 + next_0, slots_2);
    var width_1 : f32;
    if(s_13.inside_0)
    {
        width_1 = x1_1 - x0_1;
    }
    else
    {
        width_1 = 1.0f;
    }
    var dydx_0 : f32 = (y1_0 - y0_0) / width_1;
    if(s_13.inside_0)
    {
        width_1 = fused_0(x_14 - x0_1, dydx_0, y0_0);
    }
    else
    {
        width_1 = y0_0;
    }
    return width_1;
}

fn s_fwd_spline_0( xs_5 : u32,  ys_2 : u32,  n_6 : u32,  x_15 : f32,  dpslots_0 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S127 : u32 = xs_5 * u32(16);
    var s_14 : Segment_0 = segment_0(_S127, n_6, x_15);
    var next_1 : u32;
    if(s_14.inside_0)
    {
        next_1 = s_14.start_0 + u32(1);
    }
    else
    {
        next_1 = s_14.start_0;
    }
    var _S128 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( dpslots_0.primal_0, dpslots_0.differential_0 );
    var _S129 : DiffPair_float_0 = entry_forward_0(_S127 + s_14.start_0, _S128);
    var _S130 : DiffPair_float_0 = entry_forward_0(_S127 + next_1, _S128);
    var _S131 : u32 = ys_2 * u32(16);
    var _S132 : DiffPair_float_0 = entry_forward_0(_S131 + s_14.start_0, _S128);
    var _S133 : DiffPair_float_0 = entry_forward_0(_S131 + next_1, _S128);
    var width_2 : f32;
    var s_diff_width_0 : f32;
    if(s_14.inside_0)
    {
        var _S134 : f32 = _S130.differential_0 - _S129.differential_0;
        width_2 = _S130.primal_0 - _S129.primal_0;
        s_diff_width_0 = _S134;
    }
    else
    {
        width_2 = 1.0f;
        s_diff_width_0 = 0.0f;
    }
    var _S135 : f32 = _S133.primal_0 - _S132.primal_0;
    var dydx_1 : f32 = _S135 / width_2;
    var s_diff_dydx_0 : f32 = ((_S133.differential_0 - _S132.differential_0) * width_2 - _S135 * s_diff_width_0) / (width_2 * width_2);
    if(s_14.inside_0)
    {
        var _S136 : DiffPair_float_0 = DiffPair_float_0( x_15 - _S129.primal_0, 0.0f - _S129.differential_0 );
        var _S137 : DiffPair_float_0 = DiffPair_float_0( dydx_1, s_diff_dydx_0 );
        var _S138 : DiffPair_float_0 = DiffPair_float_0( _S132.primal_0, _S132.differential_0 );
        var _S139 : DiffPair_float_0 = fused_forward_0(_S136, _S137, _S138);
        width_2 = _S139.primal_0;
        s_diff_width_0 = _S139.differential_0;
    }
    else
    {
        width_2 = _S132.primal_0;
        s_diff_width_0 = _S132.differential_0;
    }
    var _S140 : DiffPair_float_0 = DiffPair_float_0( width_2, s_diff_width_0 );
    return _S140;
}

fn manual_gain_0( _S141 : i32,  _S142 : i32) -> f32
{
    return max(0.0f, params_0.lens_0.strength_0 * vignette_spline_0(hypot_refined_0(f32(_S141) - params_0.lens_0.w2_0, f32(_S142) - params_0.lens_0.h2_0, params_0.lens_0.zero_0) * params_0.lens_0.r_0));
}

fn brightness_0( _S143 : i32,  _S144 : i32,  _S145 : vec4<f32>) -> f32
{
    return max(9.9999997473787516e-05f, spline_0(u32(4), u32(5), params_0.lens_0.nc_0, params_0.lens_0.r_0 * hypot_refined_0(f32(_S143) - params_0.lens_0.w2_0, f32(_S144) - params_0.lens_0.h2_0, params_0.lens_0.zero_0), _S145));
}

@compute
@workgroup_size(16, 16, 1)
fn vignette(@builtin(global_invocation_id) id_2 : vec3<u32>)
{
    var _S146 : u32 = id_2.x;
    var _S147 : bool;
    if((_S146 >= (params_0.pass_0.width_0)))
    {
        _S147 = true;
    }
    else
    {
        _S147 = ((id_2.y) >= (params_0.pass_0.height_0));
    }
    if(_S147)
    {
        return;
    }
    var i_4 : u32 = id_2.y * params_0.lens_0.input_size_0.x + _S146;
    var _S148 : vec2<i32> = vec2<i32>(params_0.lens_0.input_origin_0 + id_2.xy);
    var v_7 : vec4<f32> = input_0[i_4];
    var v_8 : vec4<f32>;
    if(((params_0.lens_0.strength_0) > 0.0f))
    {
        v_8 = vec4<f32>(vec3<f32>((1.0f + manual_gain_0(_S148.x, _S148.y))) * v_7.xyz, v_7.w);
    }
    else
    {
        v_8 = v_7;
    }
    if((((params_0.lens_0.flags_0) & (u32(2)))) != u32(0))
    {
        v_8 = v_8 / vec4<f32>(brightness_0(_S148.x, _S148.y, vec4<f32>(0.0f)));
    }
    output_0[i_4] = v_8;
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

fn bilinear_0( v_9 : f32) -> f32
{
    return 1.0f - abs(v_9);
}

fn s_fwd_bilinear_0( dpv_0 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S149 : DiffPair_float_0 = DiffPair_float_0( dpv_0.primal_0, dpv_0.differential_0 );
    var _S150 : DiffPair_float_0 = _d_abs_0(_S149);
    var _S151 : DiffPair_float_0 = DiffPair_float_0( 1.0f - _S150.primal_0, 0.0f - _S150.differential_0 );
    return _S151;
}

fn bicubic_0( v_10 : f32) -> f32
{
    var a_12 : f32 = abs(v_10);
    var t2_0 : f32 = v_10 * v_10;
    var t5_0 : f32 = 5.0f * a_12;
    var r12_0 : f32 = (a_12 * (t5_0 - 8.0f - t2_0) + 4.0f) * 0.5f;
    var r01_0 : f32 = ((3.0f * t2_0 - t5_0) * a_12 + 2.0f) * 0.5f;
    var _S152 : f32;
    if((a_12 <= 1.0f))
    {
        _S152 = r01_0;
    }
    else
    {
        _S152 = r12_0;
    }
    return _S152;
}

fn s_fwd_bicubic_0( dpv_1 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S153 : DiffPair_float_0 = DiffPair_float_0( dpv_1.primal_0, dpv_1.differential_0 );
    var _S154 : DiffPair_float_0 = _d_abs_0(_S153);
    var t2_1 : f32 = dpv_1.primal_0 * dpv_1.primal_0;
    var _S155 : f32 = dpv_1.differential_0 * dpv_1.primal_0;
    var s_diff_t2_0 : f32 = _S155 + _S155;
    var t5_1 : f32 = 5.0f * _S154.primal_0;
    var _S156 : f32 = _S154.differential_0 * 5.0f;
    var _S157 : f32 = t5_1 - 8.0f - t2_1;
    var r12_1 : f32 = (_S154.primal_0 * _S157 + 4.0f) * 0.5f;
    var _S158 : f32 = (_S154.differential_0 * _S157 + (_S156 - s_diff_t2_0) * _S154.primal_0) * 0.5f;
    var _S159 : f32 = 3.0f * t2_1 - t5_1;
    var r01_1 : f32 = (_S159 * _S154.primal_0 + 2.0f) * 0.5f;
    var _S160 : f32 = ((s_diff_t2_0 * 3.0f - _S156) * _S154.primal_0 + _S154.differential_0 * _S159) * 0.5f;
    var _S161 : f32;
    var _S162 : f32;
    if(((_S154.primal_0) <= 1.0f))
    {
        _S161 = r01_1;
        _S162 = _S160;
    }
    else
    {
        _S161 = r12_1;
        _S162 = _S158;
    }
    var _S163 : DiffPair_float_0 = DiffPair_float_0( _S161, _S162 );
    return _S163;
}

fn sin_fast_0( x_16 : f32) -> f32
{
    var scaled_0 : f32 = 0.40528470277786255f * x_16 * (3.1415927410125732f - abs(x_16));
    return scaled_0 * (0.22499999403953552f * (abs(scaled_0) - 1.0f) + 1.0f);
}

fn s_fwd_sin_fast_0( dpx_4 : DiffPair_float_0) -> DiffPair_float_0
{
    var _S164 : f32 = 0.40528470277786255f * dpx_4.primal_0;
    var _S165 : DiffPair_float_0 = DiffPair_float_0( dpx_4.primal_0, dpx_4.differential_0 );
    var _S166 : DiffPair_float_0 = _d_abs_0(_S165);
    var _S167 : f32 = 3.1415927410125732f - _S166.primal_0;
    var scaled_1 : f32 = _S164 * _S167;
    var s_diff_scaled_0 : f32 = dpx_4.differential_0 * 0.40528470277786255f * _S167 + (0.0f - _S166.differential_0) * _S164;
    var _S168 : DiffPair_float_0 = DiffPair_float_0( scaled_1, s_diff_scaled_0 );
    var _S169 : DiffPair_float_0 = _d_abs_0(_S168);
    var _S170 : f32 = 0.22499999403953552f * (_S169.primal_0 - 1.0f) + 1.0f;
    var _S171 : DiffPair_float_0 = DiffPair_float_0( scaled_1 * _S170, s_diff_scaled_0 * _S170 + _S169.differential_0 * 0.22499999403953552f * scaled_1 );
    return _S171;
}

fn lanczos_0( w_0 : f32,  v_11 : f32) -> f32
{
    var a_13 : i32 = i32(v_11);
    var r_18 : f32 = v_11 - f32(a_13);
    var sign_2 : f32;
    if(((a_13 & (i32(1)))) != i32(0))
    {
        sign_2 = -1.0f;
    }
    else
    {
        sign_2 = 1.0f;
    }
    return (w_0 * sign_2 * sin_fast_0(3.1415927410125732f * r_18) * sin_fast_0(3.1415927410125732f * v_11 / w_0) + 9.99999971718068537e-10f) / (9.8696050643920898f * v_11 * v_11 + 9.99999971718068537e-10f);
}

fn s_fwd_lanczos_0( w_1 : f32,  dpv_2 : DiffPair_float_0) -> DiffPair_float_0
{
    var a_14 : i32 = i32(dpv_2.primal_0);
    var r_19 : f32 = dpv_2.primal_0 - f32(a_14);
    var sign_3 : f32;
    if(((a_14 & (i32(1)))) != i32(0))
    {
        sign_3 = -1.0f;
    }
    else
    {
        sign_3 = 1.0f;
    }
    var _S172 : f32 = w_1 * sign_3;
    var _S173 : f32 = dpv_2.differential_0 * 3.1415927410125732f;
    var _S174 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * r_19, _S173 );
    var _S175 : DiffPair_float_0 = s_fwd_sin_fast_0(_S174);
    var _S176 : f32 = _S172 * _S175.primal_0;
    var _S177 : DiffPair_float_0 = DiffPair_float_0( 3.1415927410125732f * dpv_2.primal_0 / w_1, _S173 / w_1 );
    var _S178 : DiffPair_float_0 = s_fwd_sin_fast_0(_S177);
    var num_0 : f32 = _S176 * _S178.primal_0 + 9.99999971718068537e-10f;
    var _S179 : f32 = 9.8696050643920898f * dpv_2.primal_0;
    var denom_0 : f32 = _S179 * dpv_2.primal_0 + 9.99999971718068537e-10f;
    var _S180 : DiffPair_float_0 = DiffPair_float_0( num_0 / denom_0, ((_S175.differential_0 * _S172 * _S178.primal_0 + _S178.differential_0 * _S176) * denom_0 - num_0 * (dpv_2.differential_0 * 9.8696050643920898f * dpv_2.primal_0 + dpv_2.differential_0 * _S179)) / (denom_0 * denom_0) );
    return _S180;
}

fn tap_0( itor_1 : i32,  v_12 : f32) -> f32
{
    switch(itor_1)
    {
    case i32(0):
        {
            return bilinear_0(v_12);
        }
    case i32(1):
        {
            return bicubic_0(v_12);
        }
    case i32(2):
        {
            return lanczos_0(2.0f, v_12);
        }
    default :
        {
            return lanczos_0(3.0f, v_12);
        }
    }
}

fn s_fwd_tap_0( itor_2 : i32,  dpv_3 : DiffPair_float_0) -> DiffPair_float_0
{
    switch(itor_2)
    {
    case i32(0):
        {
            var _S181 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S182 : DiffPair_float_0 = s_fwd_bilinear_0(_S181);
            var _S183 : DiffPair_float_0 = DiffPair_float_0( _S182.primal_0, _S182.differential_0 );
            return _S183;
        }
    case i32(1):
        {
            var _S184 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S185 : DiffPair_float_0 = s_fwd_bicubic_0(_S184);
            var _S186 : DiffPair_float_0 = DiffPair_float_0( _S185.primal_0, _S185.differential_0 );
            return _S186;
        }
    case i32(2):
        {
            var _S187 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S188 : DiffPair_float_0 = s_fwd_lanczos_0(2.0f, _S187);
            var _S189 : DiffPair_float_0 = DiffPair_float_0( _S188.primal_0, _S188.differential_0 );
            return _S189;
        }
    default :
        {
            var _S190 : DiffPair_float_0 = DiffPair_float_0( dpv_3.primal_0, dpv_3.differential_0 );
            var _S191 : DiffPair_float_0 = s_fwd_lanczos_0(3.0f, _S190);
            var _S192 : DiffPair_float_0 = DiffPair_float_0( _S191.primal_0, _S191.differential_0 );
            return _S192;
        }
    }
}

fn taps_0( itor_3 : i32,  t_3 : f32,  k_5 : ptr<function, array<f32, i32(6)>>,  first_1 : ptr<function, i32>) -> f32
{
    var w_2 : i32 = width_3(itor_3);
    var _S193 : i32 = i32(floor(t_3)) - w_2 + i32(1);
    (*first_1) = _S193;
    var _S194 : f32 = t_3 - f32(_S193);
    var _S195 : i32 = i32(2) * w_2;
    var _S196 : f32;
    if((i32(0) < _S195))
    {
        _S196 = tap_0(itor_3, _S194);
    }
    else
    {
        _S196 = 0.0f;
    }
    (*k_5)[i32(0)] = _S196;
    var _S197 : f32;
    if((i32(1) < _S195))
    {
        _S197 = tap_0(itor_3, _S194 - 1.0f);
    }
    else
    {
        _S197 = 0.0f;
    }
    (*k_5)[i32(1)] = _S197;
    var norm_0 : f32 = _S196 + _S197;
    if((i32(2) < _S195))
    {
        _S196 = tap_0(itor_3, _S194 - 2.0f);
    }
    else
    {
        _S196 = 0.0f;
    }
    (*k_5)[i32(2)] = _S196;
    var norm_1 : f32 = norm_0 + _S196;
    if((i32(3) < _S195))
    {
        _S196 = tap_0(itor_3, _S194 - 3.0f);
    }
    else
    {
        _S196 = 0.0f;
    }
    (*k_5)[i32(3)] = _S196;
    var norm_2 : f32 = norm_1 + _S196;
    if((i32(4) < _S195))
    {
        _S196 = tap_0(itor_3, _S194 - 4.0f);
    }
    else
    {
        _S196 = 0.0f;
    }
    (*k_5)[i32(4)] = _S196;
    var norm_3 : f32 = norm_2 + _S196;
    if((i32(5) < _S195))
    {
        _S196 = tap_0(itor_3, _S194 - 5.0f);
    }
    else
    {
        _S196 = 0.0f;
    }
    (*k_5)[i32(5)] = _S196;
    var norm_4 : f32 = norm_3 + _S196;
    var _S198 : bool;
    if(itor_3 == i32(0))
    {
        _S198 = true;
    }
    else
    {
        _S198 = itor_3 == i32(1);
    }
    if(_S198)
    {
        _S196 = 1.0f;
    }
    else
    {
        _S196 = norm_4;
    }
    return _S196;
}

struct DiffPair_arrayx3Cfloatx2C6x3E_0
{
     primal_0 : array<f32, i32(6)>,
     differential_0 : array<f32, i32(6)>,
};

fn s_fwd_taps_0( itor_4 : i32,  dpt_0 : DiffPair_float_0,  dpk_0 : ptr<function, DiffPair_arrayx3Cfloatx2C6x3E_0>,  first_2 : ptr<function, i32>) -> DiffPair_float_0
{
    var w_3 : i32 = width_3(itor_4);
    var _S199 : i32 = i32(floor(dpt_0.primal_0)) - w_3 + i32(1);
    var _S200 : f32 = dpt_0.primal_0 - f32(_S199);
    var _S201 : i32 = i32(2) * w_3;
    var _S202 : DiffPair_float_0 = DiffPair_float_0( _S200, dpt_0.differential_0 );
    var _S203 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S202);
    var _S204 : bool = (i32(1) < _S201);
    var _S205 : DiffPair_float_0 = DiffPair_float_0( _S200 - 1.0f, dpt_0.differential_0 );
    var _S206 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S205);
    var _S207 : bool = (i32(2) < _S201);
    var _S208 : DiffPair_float_0 = DiffPair_float_0( _S200 - 2.0f, dpt_0.differential_0 );
    var _S209 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S208);
    var _S210 : bool = (i32(3) < _S201);
    var _S211 : DiffPair_float_0 = DiffPair_float_0( _S200 - 3.0f, dpt_0.differential_0 );
    var _S212 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S211);
    var _S213 : bool = (i32(4) < _S201);
    var _S214 : DiffPair_float_0 = DiffPair_float_0( _S200 - 4.0f, dpt_0.differential_0 );
    var _S215 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S214);
    var _S216 : bool = (i32(5) < _S201);
    var _S217 : DiffPair_float_0 = DiffPair_float_0( _S200 - 5.0f, dpt_0.differential_0 );
    var _S218 : DiffPair_float_0 = s_fwd_tap_0(itor_4, _S217);
    var _S219 : bool = itor_4 == i32(0);
    var _S220 : bool = itor_4 == i32(1);
    var _S221 : f32;
    var _S222 : f32;
    if((i32(0) < _S201))
    {
        _S221 = _S203.primal_0;
        _S222 = _S203.differential_0;
    }
    else
    {
        _S221 = 0.0f;
        _S222 = 0.0f;
    }
    var _S223 : f32;
    var _S224 : f32;
    if(_S204)
    {
        _S223 = _S206.primal_0;
        _S224 = _S206.differential_0;
    }
    else
    {
        _S223 = 0.0f;
        _S224 = 0.0f;
    }
    var norm_5 : f32 = _S221 + _S223;
    var s_diff_norm_0 : f32 = _S222 + _S224;
    var _S225 : f32;
    var _S226 : f32;
    if(_S207)
    {
        _S225 = _S209.primal_0;
        _S226 = _S209.differential_0;
    }
    else
    {
        _S225 = 0.0f;
        _S226 = 0.0f;
    }
    var norm_6 : f32 = norm_5 + _S225;
    var s_diff_norm_1 : f32 = s_diff_norm_0 + _S226;
    var _S227 : f32;
    var _S228 : f32;
    if(_S210)
    {
        _S227 = _S212.primal_0;
        _S228 = _S212.differential_0;
    }
    else
    {
        _S227 = 0.0f;
        _S228 = 0.0f;
    }
    var norm_7 : f32 = norm_6 + _S227;
    var s_diff_norm_2 : f32 = s_diff_norm_1 + _S228;
    var _S229 : f32;
    var _S230 : f32;
    if(_S213)
    {
        _S229 = _S215.primal_0;
        _S230 = _S215.differential_0;
    }
    else
    {
        _S229 = 0.0f;
        _S230 = 0.0f;
    }
    var norm_8 : f32 = norm_7 + _S229;
    var s_diff_norm_3 : f32 = s_diff_norm_2 + _S230;
    var _S231 : f32;
    var _S232 : f32;
    if(_S216)
    {
        _S231 = _S218.primal_0;
        _S232 = _S218.differential_0;
    }
    else
    {
        _S231 = 0.0f;
        _S232 = 0.0f;
    }
    var _S233 : array<f32, i32(6)> = array<f32, i32(6)>( _S221, _S223, _S225, _S227, _S229, _S231 );
    var _S234 : array<f32, i32(6)> = array<f32, i32(6)>( _S222, _S224, _S226, _S228, _S230, _S232 );
    var norm_9 : f32 = norm_8 + _S231;
    var s_diff_norm_4 : f32 = s_diff_norm_3 + _S232;
    var _S235 : bool;
    if(_S219)
    {
        _S235 = true;
    }
    else
    {
        _S235 = _S220;
    }
    if(_S235)
    {
        _S221 = 1.0f;
        _S222 = 0.0f;
    }
    else
    {
        _S221 = norm_9;
        _S222 = s_diff_norm_4;
    }
    (*first_2) = _S199;
    var _S236 : DiffPair_float_0 = DiffPair_float_0( _S221, _S222 );
    (*dpk_0).primal_0 = _S233;
    (*dpk_0).differential_0 = _S234;
    return _S236;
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
    var _S237 : f32 = at_3.x;
    var p_14 : Pixel4c_0;
    var _S238 : array<f32, i32(6)> = p_14.kx_0;
    var first_x_0 : i32;
    var normh_0 : f32 = taps_0(itor_5, _S237, &(_S238), &(first_x_0));
    p_14.kx_0 = _S238;
    var _S239 : f32 = at_3.y;
    var _S240 : array<f32, i32(6)> = p_14.ky_0;
    var first_y_0 : i32;
    var normv_0 : f32 = taps_0(itor_5, _S239, &(_S240), &(first_y_0));
    p_14.ky_0 = _S240;
    p_14.scale_1 = 1.0f / (normh_0 * normv_0);
    var w_4 : i32 = width_3(itor_5);
    p_14.x0_2 = first_x_0;
    p_14.y0_1 = first_y_0;
    var ix_0 : i32 = first_x_0 + w_4 - i32(1);
    var iy_0 : i32 = first_y_0 + w_4 - i32(1);
    var _S241 : i32 = i32(size_0.x);
    p_14.last_x_0 = _S241 - i32(1);
    var _S242 : i32 = i32(size_0.y);
    p_14.last_y_0 = _S242 - i32(1);
    p_14.count_0 = i32(2) * w_4;
    var _S243 : bool;
    if((ix_0 < i32(-1)))
    {
        _S243 = true;
    }
    else
    {
        _S243 = (iy_0 < i32(-1));
    }
    if(_S243)
    {
        _S243 = true;
    }
    else
    {
        _S243 = (ix_0 >= _S241);
    }
    if(_S243)
    {
        _S243 = true;
    }
    else
    {
        _S243 = (iy_0 >= _S242);
    }
    p_14.outside_0 = _S243;
    return p_14;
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
    var _S244 : f32 = dpat_0.primal_0.x;
    var _S245 : f32 = dpat_0.differential_0.x;
    var _S246 : i32 = i32(0);
    var _S247 : DiffPair_float_0 = DiffPair_float_0( _S244, _S245 );
    var _S248 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S249 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S247, &(_S248), &(_S246));
    var _S250 : array<f32, i32(6)> = _S248.primal_0;
    var _S251 : array<f32, i32(6)> = _S248.differential_0;
    var _S252 : i32 = _S246;
    var _S253 : f32 = dpat_0.primal_0.y;
    var _S254 : f32 = dpat_0.differential_0.y;
    var _S255 : i32 = i32(0);
    var _S256 : DiffPair_float_0 = DiffPair_float_0( _S253, _S254 );
    var _S257 : DiffPair_arrayx3Cfloatx2C6x3E_0;
    var _S258 : DiffPair_float_0 = s_fwd_taps_0(itor_6, _S256, &(_S257), &(_S255));
    var _S259 : array<f32, i32(6)> = _S257.primal_0;
    var _S260 : array<f32, i32(6)> = _S257.differential_0;
    var _S261 : i32 = _S255;
    var _S262 : f32 = _S249.primal_0 * _S258.primal_0;
    var _S263 : f32 = 1.0f / _S262;
    var _S264 : f32 = (0.0f - (_S249.differential_0 * _S258.primal_0 + _S258.differential_0 * _S249.primal_0)) / (_S262 * _S262);
    var w_5 : i32 = width_3(itor_6);
    var ix_1 : i32 = _S246 + w_5 - i32(1);
    var iy_1 : i32 = _S255 + w_5 - i32(1);
    var _S265 : i32 = i32(size_1.x);
    var _S266 : i32 = _S265 - i32(1);
    var _S267 : i32 = i32(size_1.y);
    var _S268 : i32 = _S267 - i32(1);
    var _S269 : i32 = i32(2) * w_5;
    var _S270 : bool;
    if((ix_1 < i32(-1)))
    {
        _S270 = true;
    }
    else
    {
        _S270 = (iy_1 < i32(-1));
    }
    if(_S270)
    {
        _S270 = true;
    }
    else
    {
        _S270 = (ix_1 >= _S265);
    }
    if(_S270)
    {
        _S270 = true;
    }
    else
    {
        _S270 = (iy_1 >= _S267);
    }
    var _S271 : Pixel4c_0 = Pixel4c_0( _S250, _S259, _S263, _S252, _S261, _S266, _S268, _S269, _S270 );
    var _S272 : Pixel4c_Differential_0 = Pixel4c_Differential_0( _S251, _S260, _S264 );
    var _S273 : DiffPair_Pixel4c_0 = DiffPair_Pixel4c_0( _S271, _S272 );
    return _S273;
}

fn mirror_0( i_5 : i32,  last_0 : i32) -> i32
{
    if((i_5 < i32(0)))
    {
        return - i_5;
    }
    if((i_5 > last_0))
    {
        return i32(2) * last_0 - i_5;
    }
    return i_5;
}

fn Pixel4c_row_0( this_0 : Pixel4c_0,  i_6 : i32) -> i32
{
    return mirror_0(this_0.y0_1 + i_6, this_0.last_y_0);
}

fn Pixel4c_column_0( this_1 : Pixel4c_0,  j_0 : i32) -> i32
{
    return mirror_0(this_1.x0_2 + j_0, this_1.last_x_0);
}

fn position_0( _S274 : vec2<f32>,  _S275 : f32,  _S276 : u32,  _S277 : vec4<f32>) -> vec2<f32>
{
    var d_5 : f32 = spline_0(u32(0), u32(1) + _S276, params_0.lens_0.nc_0, _S275, _S277);
    return clamp(vec2<f32>(fused_0(d_5, _S274.x, params_0.lens_0.w2_0) - f32(params_0.lens_0.bounds_0.x), fused_0(d_5, _S274.y, params_0.lens_0.h2_0) - f32(params_0.lens_0.bounds_0.y)), vec2<f32>(0.0f), vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f));
}

fn tap_1( _S278 : i32,  _S279 : i32,  _S280 : vec4<f32>,  _S281 : bool) -> vec4<f32>
{
    var offset_0 : vec2<i32> = vec2<i32>(params_0.lens_0.bounds_0.xy) - vec2<i32>(params_0.lens_0.input_origin_0);
    var s_15 : vec4<f32> = input_0[(_S279 + offset_0.y) * i32(params_0.lens_0.input_size_0.x) + _S278 + offset_0.x];
    var _S282 : bool;
    if(!_S281)
    {
        _S282 = true;
    }
    else
    {
        _S282 = (((params_0.lens_0.flags_0) & (u32(2)))) == u32(0);
    }
    if(_S282)
    {
        return s_15;
    }
    return s_15;
}

fn sample_0( _S283 : vec2<f32>,  _S284 : vec4<f32>,  _S285 : bool) -> vec4<f32>
{
    var k_6 : Pixel4c_0 = pixel4c_0(i32(1), _S283, params_0.lens_0.bounds_0.zw);
    var _S286 : i32 = Pixel4c_row_0(k_6, i32(0));
    var _S287 : i32 = Pixel4c_column_0(k_6, i32(0));
    var _S288 : vec4<f32> = vec4<f32>(k_6.kx_0[i32(0)]);
    var _S289 : i32 = Pixel4c_column_0(k_6, i32(1));
    var _S290 : vec4<f32> = vec4<f32>(k_6.kx_0[i32(1)]);
    var _S291 : i32 = Pixel4c_column_0(k_6, i32(2));
    var _S292 : vec4<f32> = vec4<f32>(k_6.kx_0[i32(2)]);
    var _S293 : i32 = Pixel4c_column_0(k_6, i32(3));
    var _S294 : vec4<f32> = vec4<f32>(k_6.kx_0[i32(3)]);
    var _S295 : i32 = Pixel4c_row_0(k_6, i32(1));
    var _S296 : i32 = Pixel4c_row_0(k_6, i32(2));
    var _S297 : i32 = Pixel4c_row_0(k_6, i32(3));
    return (vec4<f32>(k_6.ky_0[i32(0)]) * (_S288 * tap_1(_S287, _S286, _S284, _S285) + _S290 * tap_1(_S289, _S286, _S284, _S285) + _S292 * tap_1(_S291, _S286, _S284, _S285) + _S294 * tap_1(_S293, _S286, _S284, _S285)) + vec4<f32>(k_6.ky_0[i32(1)]) * (_S288 * tap_1(_S287, _S295, _S284, _S285) + _S290 * tap_1(_S289, _S295, _S284, _S285) + _S292 * tap_1(_S291, _S295, _S284, _S285) + _S294 * tap_1(_S293, _S295, _S284, _S285)) + vec4<f32>(k_6.ky_0[i32(2)]) * (_S288 * tap_1(_S287, _S296, _S284, _S285) + _S290 * tap_1(_S289, _S296, _S284, _S285) + _S292 * tap_1(_S291, _S296, _S284, _S285) + _S294 * tap_1(_S293, _S296, _S284, _S285)) + vec4<f32>(k_6.ky_0[i32(3)]) * (_S288 * tap_1(_S287, _S297, _S284, _S285) + _S290 * tap_1(_S289, _S297, _S284, _S285) + _S292 * tap_1(_S291, _S297, _S284, _S285) + _S294 * tap_1(_S293, _S297, _S284, _S285))) * vec4<f32>(k_6.scale_1);
}

fn lens_1( _S298 : vec2<u32>,  _S299 : vec4<f32>,  _S300 : bool) -> vec4<f32>
{
    var at_4 : vec2<u32> = params_0.lens_0.output_origin_0 + _S298;
    var _S301 : f32 = (f32(at_4.x) - params_0.lens_0.w2_0) * params_0.lens_0.inv_scale_md_0;
    var _S302 : f32 = (f32(at_4.y) - params_0.lens_0.h2_0) * params_0.lens_0.inv_scale_md_0;
    var centred_0 : vec2<f32> = vec2<f32>(_S301, _S302);
    var radius_1 : f32 = params_0.lens_0.r_0 * hypot_refined_0(_S301, _S302, params_0.lens_0.zero_0);
    var _S303 : vec4<f32> = sample_0(position_0(centred_0, radius_1, u32(1), _S299), _S299, _S300);
    return vec4<f32>(sample_0(position_0(centred_0, radius_1, u32(0), _S299), _S299, _S300).x, _S303.y, sample_0(position_0(centred_0, radius_1, u32(2), _S299), _S299, _S300).z, _S303.w);
}

@compute
@workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id_3 : vec3<u32>)
{
    var _S304 : u32 = id_3.x;
    var _S305 : bool;
    if((_S304 >= (params_0.pass_0.width_0)))
    {
        _S305 = true;
    }
    else
    {
        _S305 = ((id_3.y) >= (params_0.pass_0.height_0));
    }
    if(_S305)
    {
        return;
    }
    output_0[id_3.y * params_0.pass_0.width_0 + _S304] = lens_1(id_3.xy, vec4<f32>(0.0f), false);
    return;
}

fn modifier_0() -> Modifier_0
{
    var m_9 : Modifier_0;
    m_9.frame_0 = vec4<f32>(table_0[u32(0)], table_0[u32(1)], table_0[u32(2)], table_0[u32(3)]);
    m_9.vignetting_0 = vec4<f32>(table_0[u32(4)], table_0[u32(5)], table_0[u32(6)], table_0[u32(7)]);
    m_9.maps_0 = vec4<f32>(table_0[u32(8)], table_0[u32(9)], table_0[u32(10)], table_0[u32(11)]);
    m_9.distortion_0 = vec4<f32>(table_0[u32(12)], table_0[u32(13)], table_0[u32(14)], table_0[u32(15)]);
    m_9.tca_0 = vec4<f32>(table_0[u32(16)], table_0[u32(17)], table_0[u32(18)], table_0[u32(19)]);
    m_9.tca_b_0 = vec4<f32>(table_0[u32(20)], table_0[u32(21)], table_0[u32(22)], table_0[u32(23)]);
    m_9.projection_0 = vec4<f32>(table_0[u32(24)], table_0[u32(25)], table_0[u32(26)], table_0[u32(27)]);
    m_9.checks_0 = vec4<f32>(table_0[u32(28)], table_0[u32(29)], table_0[u32(30)], table_0[u32(31)]);
    m_9.rounding_0 = vec4<f32>(table_0[u32(32)], table_0[u32(33)], table_0[u32(34)], table_0[u32(35)]);
    m_9.stand_in_0 = vec4<f32>(table_0[u32(36)], table_0[u32(37)], table_0[u32(38)], table_0[u32(39)]);
    m_9.mode_0 = vec4<f32>(table_0[u32(40)], table_0[u32(41)], table_0[u32(42)], table_0[u32(43)]);
    m_9.rim_0 = vec4<f32>(table_0[u32(44)], table_0[u32(45)], table_0[u32(46)], table_0[u32(47)]);
    m_9.rim_top_0 = vec4<f32>(table_0[u32(48)], table_0[u32(49)], table_0[u32(50)], table_0[u32(51)]);
    return m_9;
}

fn vignetting_1( m_10 : Modifier_0) -> bool
{
    return (m_10.maps_0.w) != 0.0f;
}

fn warps_0( m_11 : Modifier_0) -> bool
{
    return (m_11.mode_0.y) != 0.0f;
}

fn normalized_0( pixel_0 : vec2<f32>,  m_12 : Modifier_0) -> vec2<f32>
{
    var zero_11 : u32 = (bitcast<u32>((m_12.rim_0.w)));
    var _S306 : f32 = m_12.frame_0.x;
    return vec2<f32>(product_less_0(pixel_0.x, _S306, m_12.frame_0.y, zero_11), product_less_0(pixel_0.y, _S306, m_12.frame_0.z, zero_11)) + (pixel_0 * vec2<f32>(m_12.rounding_0.x) - m_12.rounding_0.yz);
}

fn vignetting_factor_0( point_1 : vec2<f32>,  m_13 : Modifier_0) -> f32
{
    var _S307 : f32 = m_13.vignetting_0.w;
    var x_17 : f32 = point_1.x * _S307;
    var y_6 : f32 = point_1.y * _S307;
    var r2_1 : f32 = x_17 * x_17 + y_6 * y_6;
    var r4_0 : f32 = r2_1 * r2_1;
    var c_9 : f32 = 1.0f + (m_13.vignetting_0.x * r2_1 + (m_13.vignetting_0.y * r4_0 + m_13.vignetting_0.z * (r4_0 * r2_1)));
    if((c_9 <= 0.0f))
    {
        return 0.0f;
    }
    var _S308 : f32;
    if(reverse_0(m_13))
    {
        _S308 = c_9;
    }
    else
    {
        _S308 = 1.0f / c_9;
    }
    return _S308;
}

@compute
@workgroup_size(16, 16, 1)
fn lensfun_vignette(@builtin(global_invocation_id) id_4 : vec3<u32>)
{
    var _S309 : u32 = id_4.x;
    var _S310 : bool;
    if((_S309 >= (params_0.pass_0.width_0)))
    {
        _S310 = true;
    }
    else
    {
        _S310 = ((id_4.y) >= (params_0.pass_0.height_0));
    }
    if(_S310)
    {
        return;
    }
    var i_7 : u32 = id_4.y * params_0.lens_0.input_size_0.x + _S309;
    var _S311 : vec2<i32> = vec2<i32>(params_0.lens_0.input_origin_0 + id_4.xy);
    var v_13 : vec4<f32> = input_0[i_7];
    var v_14 : vec4<f32>;
    if(((params_0.lens_0.strength_0) > 0.0f))
    {
        v_14 = vec4<f32>(vec3<f32>((1.0f + manual_gain_0(_S311.x, _S311.y))) * v_13.xyz, v_13.w);
    }
    else
    {
        v_14 = v_13;
    }
    var m_14 : Modifier_0 = modifier_0();
    if(vignetting_1(m_14))
    {
        if(reverse_0(m_14))
        {
            _S310 = warps_0(m_14);
        }
        else
        {
            _S310 = false;
        }
        _S310 = !_S310;
    }
    else
    {
        _S310 = false;
    }
    if(_S310)
    {
        v_14 = vec4<f32>(v_14.xyz * vec3<f32>(vignetting_factor_0(normalized_0(vec2<f32>(_S311), m_14), m_14)), v_14.w);
    }
    output_0[i_7] = v_14;
    return;
}

fn nan_checks_0( m_15 : Modifier_0) -> bool
{
    return (m_15.checks_0.x) != 0.0f;
}

fn pixel_1( point_2 : Point_0,  m_16 : Modifier_0) -> Point_0
{
    var _S312 : Point_0 = point_2;
    var u_1 : vec2<f32> = _S312.p_0 + m_16.frame_0.yz;
    var _S313 : bool;
    if(_S312.finite_0)
    {
        _S313 = fits_0(u_1.x, m_16.frame_0.w);
    }
    else
    {
        _S313 = false;
    }
    if(_S313)
    {
        _S313 = fits_0(u_1.y, m_16.frame_0.w);
    }
    else
    {
        _S313 = false;
    }
    _S312.finite_0 = _S313;
    var _S314 : vec2<f32>;
    if(_S313)
    {
        _S314 = u_1 * vec2<f32>(m_16.frame_0.w);
    }
    else
    {
        _S314 = vec2<f32>(0.0f);
    }
    _S312.p_0 = _S314;
    return _S312;
}

fn blacked_0( point_3 : Point_0,  m_17 : Modifier_0) -> bool
{
    var _S315 : bool;
    if(nan_checks_0(m_17))
    {
        _S315 = !pixel_1(point_3, m_17).finite_0;
    }
    else
    {
        _S315 = false;
    }
    return _S315;
}

fn lensfun_position_0( _S316 : Point_0,  _S317 : Modifier_0) -> vec2<f32>
{
    var at_5 : Point_0 = pixel_1(_S316, _S317);
    var _S318 : vec4<u32> = params_0.lens_0.bounds_0;
    var last_1 : vec2<f32> = vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f);
    if(!at_5.finite_0)
    {
        return last_1;
    }
    return clamp(at_5.p_0 - vec2<f32>(_S318.xy), vec2<f32>(0.0f), last_1);
}

@compute
@workgroup_size(16, 16, 1)
fn lensfun_main(@builtin(global_invocation_id) id_5 : vec3<u32>)
{
    var _S319 : u32 = id_5.x;
    var _S320 : bool;
    if((_S319 >= (params_0.pass_0.width_0)))
    {
        _S320 = true;
    }
    else
    {
        _S320 = ((id_5.y) >= (params_0.pass_0.height_0));
    }
    if(_S320)
    {
        return;
    }
    var m_18 : Modifier_0 = modifier_0();
    var at_6 : vec2<f32> = normalized_0(vec2<f32>(params_0.lens_0.output_origin_0 + id_5.xy), m_18);
    var _S321 : Point_0 = coordinates_0(at_6, m_18);
    var _S322 : Point_0 = tca_1(_S321, false, m_18);
    var _S323 : Point_0 = tca_1(_S321, true, m_18);
    var slots_3 : vec4<f32> = vec4<f32>(0.0f);
    var red_0 : f32;
    if(blacked_0(_S322, m_18))
    {
        red_0 = 0.0f;
    }
    else
    {
        red_0 = sample_0(lensfun_position_0(_S322, m_18), slots_3, false).x;
    }
    var green_0 : vec4<f32>;
    if(blacked_0(_S321, m_18))
    {
        green_0 = slots_3;
    }
    else
    {
        green_0 = sample_0(lensfun_position_0(_S321, m_18), slots_3, false);
    }
    var blue_1 : f32;
    if(blacked_0(_S323, m_18))
    {
        blue_1 = 0.0f;
    }
    else
    {
        blue_1 = sample_0(lensfun_position_0(_S323, m_18), slots_3, false).z;
    }
    var rgb_0 : vec3<f32> = vec3<f32>(red_0, green_0.y, blue_1);
    if(reverse_0(m_18))
    {
        _S320 = vignetting_1(m_18);
    }
    else
    {
        _S320 = false;
    }
    var rgb_1 : vec3<f32>;
    if(_S320)
    {
        rgb_1 = rgb_0 * vec3<f32>(vignetting_factor_0(at_6, m_18));
    }
    else
    {
        rgb_1 = rgb_0;
    }
    output_0[id_5.y * params_0.pass_0.width_0 + _S319] = vec4<f32>(rgb_1, green_0.w);
    return;
}

fn s_fwd_position_0( _S324 : vec2<f32>,  _S325 : f32,  _S326 : u32,  _S327 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_vectorx3Cfloatx2C2x3E_0
{
    var _S328 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S327.primal_0, _S327.differential_0 );
    var _S329 : DiffPair_float_0 = s_fwd_spline_0(u32(0), u32(1) + _S326, params_0.lens_0.nc_0, _S325, _S328);
    var _S330 : DiffPair_float_0 = DiffPair_float_0( _S329.primal_0, _S329.differential_0 );
    var _S331 : DiffPair_float_0 = DiffPair_float_0( _S324.x, 0.0f );
    var _S332 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.w2_0, 0.0f );
    var _S333 : DiffPair_float_0 = fused_forward_0(_S330, _S331, _S332);
    var _S334 : DiffPair_float_0 = DiffPair_float_0( _S324.y, 0.0f );
    var _S335 : DiffPair_float_0 = DiffPair_float_0( params_0.lens_0.h2_0, 0.0f );
    var _S336 : DiffPair_float_0 = fused_forward_0(_S330, _S334, _S335);
    var _S337 : vec2<f32> = vec2<f32>(0.0f);
    var _S338 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(_S333.primal_0 - f32(params_0.lens_0.bounds_0.x), _S336.primal_0 - f32(params_0.lens_0.bounds_0.y)), vec2<f32>(_S333.differential_0, _S336.differential_0) );
    var _S339 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(0.0f), _S337 );
    var _S340 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( vec2<f32>(params_0.lens_0.bounds_0.zw) - vec2<f32>(1.0f), _S337 );
    var _S341 : DiffPair_vectorx3Cfloatx2C2x3E_0 = _d_clamp_vector_0(_S338, _S339, _S340);
    var _S342 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S341.primal_0, _S341.differential_0 );
    return _S342;
}

fn s_fwd_brightness_0( _S343 : i32,  _S344 : i32,  _S345 : DiffPair_vectorx3Cfloatx2C4x3E_0) -> DiffPair_float_0
{
    var _S346 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S345.primal_0, _S345.differential_0 );
    var _S347 : DiffPair_float_0 = s_fwd_spline_0(u32(4), u32(5), params_0.lens_0.nc_0, params_0.lens_0.r_0 * hypot_refined_0(f32(_S343) - params_0.lens_0.w2_0, f32(_S344) - params_0.lens_0.h2_0, params_0.lens_0.zero_0), _S346);
    var _S348 : DiffPair_float_0 = DiffPair_float_0( 9.9999997473787516e-05f, 0.0f );
    var _S349 : DiffPair_float_0 = DiffPair_float_0( _S347.primal_0, _S347.differential_0 );
    var _S350 : DiffPair_float_0 = _d_max_0(_S348, _S349);
    var _S351 : DiffPair_float_0 = DiffPair_float_0( _S350.primal_0, _S350.differential_0 );
    return _S351;
}

fn s_fwd_tap_1( _S352 : i32,  _S353 : i32,  _S354 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S355 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S356 : vec4<u32> = params_0.lens_0.bounds_0;
    var offset_1 : vec2<i32> = vec2<i32>(params_0.lens_0.bounds_0.xy) - vec2<i32>(params_0.lens_0.input_origin_0);
    var s_16 : vec4<f32> = input_0[(_S353 + offset_1.y) * i32(params_0.lens_0.input_size_0.x) + _S352 + offset_1.x];
    var _S357 : bool;
    if(!_S355)
    {
        _S357 = true;
    }
    else
    {
        _S357 = (((params_0.lens_0.flags_0) & (u32(2)))) == u32(0);
    }
    if(_S357)
    {
        var _S358 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_16, vec4<f32>(0.0f) );
        return _S358;
    }
    var _S359 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S354.primal_0, _S354.differential_0 );
    var _S360 : DiffPair_float_0 = s_fwd_brightness_0(i32(_S356.x) + _S352, i32(_S356.y) + _S353, _S359);
    var _S361 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( s_16, vec4<f32>(0.0f) - vec4<f32>((_S360.differential_0 / _S360.primal_0)) * s_16 );
    return _S361;
}

fn s_fwd_sample_0( _S362 : DiffPair_vectorx3Cfloatx2C2x3E_0,  _S363 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S364 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var _S365 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S362.primal_0, _S362.differential_0 );
    var _S366 : DiffPair_Pixel4c_0 = s_fwd_pixel4c_0(i32(1), _S365, params_0.lens_0.bounds_0.zw);
    var _S367 : i32 = Pixel4c_row_0(_S366.primal_0, i32(0));
    var _S368 : i32 = Pixel4c_column_0(_S366.primal_0, i32(0));
    var _S369 : i32 = Pixel4c_column_0(_S366.primal_0, i32(1));
    var _S370 : i32 = Pixel4c_column_0(_S366.primal_0, i32(2));
    var _S371 : i32 = Pixel4c_column_0(_S366.primal_0, i32(3));
    var _S372 : i32 = Pixel4c_row_0(_S366.primal_0, i32(1));
    var _S373 : i32 = Pixel4c_row_0(_S366.primal_0, i32(2));
    var _S374 : i32 = Pixel4c_row_0(_S366.primal_0, i32(3));
    var _S375 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S363.primal_0, _S363.differential_0 );
    var _S376 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S368, _S367, _S375, _S364);
    var _S377 : vec4<f32> = vec4<f32>(_S366.primal_0.kx_0[i32(0)]);
    var _S378 : vec4<f32> = vec4<f32>(_S366.differential_0.kx_1[i32(0)]);
    var _S379 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S369, _S367, _S375, _S364);
    var _S380 : vec4<f32> = vec4<f32>(_S366.primal_0.kx_0[i32(1)]);
    var _S381 : vec4<f32> = vec4<f32>(_S366.differential_0.kx_1[i32(1)]);
    var _S382 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S370, _S367, _S375, _S364);
    var _S383 : vec4<f32> = vec4<f32>(_S366.primal_0.kx_0[i32(2)]);
    var _S384 : vec4<f32> = vec4<f32>(_S366.differential_0.kx_1[i32(2)]);
    var _S385 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S371, _S367, _S375, _S364);
    var _S386 : vec4<f32> = vec4<f32>(_S366.primal_0.kx_0[i32(3)]);
    var _S387 : vec4<f32> = vec4<f32>(_S366.differential_0.kx_1[i32(3)]);
    var h_3 : vec4<f32> = _S377 * _S376.primal_0 + _S380 * _S379.primal_0 + _S383 * _S382.primal_0 + _S386 * _S385.primal_0;
    var _S388 : vec4<f32> = vec4<f32>(_S366.primal_0.ky_0[i32(0)]);
    var _S389 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S368, _S372, _S375, _S364);
    var _S390 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S369, _S372, _S375, _S364);
    var _S391 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S370, _S372, _S375, _S364);
    var _S392 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S371, _S372, _S375, _S364);
    var h_4 : vec4<f32> = _S377 * _S389.primal_0 + _S380 * _S390.primal_0 + _S383 * _S391.primal_0 + _S386 * _S392.primal_0;
    var _S393 : vec4<f32> = vec4<f32>(_S366.primal_0.ky_0[i32(1)]);
    var _S394 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S368, _S373, _S375, _S364);
    var _S395 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S369, _S373, _S375, _S364);
    var _S396 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S370, _S373, _S375, _S364);
    var _S397 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S371, _S373, _S375, _S364);
    var h_5 : vec4<f32> = _S377 * _S394.primal_0 + _S380 * _S395.primal_0 + _S383 * _S396.primal_0 + _S386 * _S397.primal_0;
    var _S398 : vec4<f32> = vec4<f32>(_S366.primal_0.ky_0[i32(2)]);
    var _S399 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S368, _S374, _S375, _S364);
    var _S400 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S369, _S374, _S375, _S364);
    var _S401 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S370, _S374, _S375, _S364);
    var _S402 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_tap_1(_S371, _S374, _S375, _S364);
    var h_6 : vec4<f32> = _S377 * _S399.primal_0 + _S380 * _S400.primal_0 + _S383 * _S401.primal_0 + _S386 * _S402.primal_0;
    var _S403 : vec4<f32> = vec4<f32>(_S366.primal_0.ky_0[i32(3)]);
    var sum_1 : vec4<f32> = _S388 * h_3 + _S393 * h_4 + _S398 * h_5 + _S403 * h_6;
    var _S404 : vec4<f32> = vec4<f32>(_S366.primal_0.scale_1);
    var _S405 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( sum_1 * _S404, (vec4<f32>(_S366.differential_0.ky_1[i32(0)]) * h_3 + (_S378 * _S376.primal_0 + _S376.differential_0 * _S377 + (_S381 * _S379.primal_0 + _S379.differential_0 * _S380) + (_S384 * _S382.primal_0 + _S382.differential_0 * _S383) + (_S387 * _S385.primal_0 + _S385.differential_0 * _S386)) * _S388 + (vec4<f32>(_S366.differential_0.ky_1[i32(1)]) * h_4 + (_S378 * _S389.primal_0 + _S389.differential_0 * _S377 + (_S381 * _S390.primal_0 + _S390.differential_0 * _S380) + (_S384 * _S391.primal_0 + _S391.differential_0 * _S383) + (_S387 * _S392.primal_0 + _S392.differential_0 * _S386)) * _S393) + (vec4<f32>(_S366.differential_0.ky_1[i32(2)]) * h_5 + (_S378 * _S394.primal_0 + _S394.differential_0 * _S377 + (_S381 * _S395.primal_0 + _S395.differential_0 * _S380) + (_S384 * _S396.primal_0 + _S396.differential_0 * _S383) + (_S387 * _S397.primal_0 + _S397.differential_0 * _S386)) * _S398) + (vec4<f32>(_S366.differential_0.ky_1[i32(3)]) * h_6 + (_S378 * _S399.primal_0 + _S399.differential_0 * _S377 + (_S381 * _S400.primal_0 + _S400.differential_0 * _S380) + (_S384 * _S401.primal_0 + _S401.differential_0 * _S383) + (_S387 * _S402.primal_0 + _S402.differential_0 * _S386)) * _S403)) * _S404 + vec4<f32>(_S366.differential_0.scale_2) * sum_1 );
    return _S405;
}

fn s_fwd_lens_0( _S406 : vec2<u32>,  _S407 : DiffPair_vectorx3Cfloatx2C4x3E_0,  _S408 : bool) -> DiffPair_vectorx3Cfloatx2C4x3E_0
{
    var at_7 : vec2<u32> = params_0.lens_0.output_origin_0 + _S406;
    var _S409 : f32 = (f32(at_7.x) - params_0.lens_0.w2_0) * params_0.lens_0.inv_scale_md_0;
    var _S410 : f32 = (f32(at_7.y) - params_0.lens_0.h2_0) * params_0.lens_0.inv_scale_md_0;
    var centred_1 : vec2<f32> = vec2<f32>(_S409, _S410);
    var radius_2 : f32 = params_0.lens_0.r_0 * hypot_refined_0(_S409, _S410, params_0.lens_0.zero_0);
    var _S411 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( _S407.primal_0, _S407.differential_0 );
    var _S412 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(0), _S411);
    var _S413 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S412.primal_0, _S412.differential_0 );
    var _S414 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S413, _S411, _S408);
    var _S415 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(1), _S411);
    var _S416 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S415.primal_0, _S415.differential_0 );
    var _S417 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S416, _S411, _S408);
    var _S418 : DiffPair_vectorx3Cfloatx2C2x3E_0 = s_fwd_position_0(centred_1, radius_2, u32(2), _S411);
    var _S419 : DiffPair_vectorx3Cfloatx2C2x3E_0 = DiffPair_vectorx3Cfloatx2C2x3E_0( _S418.primal_0, _S418.differential_0 );
    var _S420 : DiffPair_vectorx3Cfloatx2C4x3E_0 = s_fwd_sample_0(_S419, _S411, _S408);
    var _S421 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(_S414.primal_0.x, _S417.primal_0.y, _S420.primal_0.z, _S417.primal_0.w), vec4<f32>(_S414.differential_0.x, _S417.differential_0.y, _S420.differential_0.z, _S417.differential_0.w) );
    return _S421;
}

fn along_1( _S422 : vec4<f32>,  _S423 : vec2<u32>) -> vec4<f32>
{
    var _S424 : DiffPair_vectorx3Cfloatx2C4x3E_0 = DiffPair_vectorx3Cfloatx2C4x3E_0( vec4<f32>(0.0f), _S422 );
    return s_fwd_lens_0(_S423, _S424, true).differential_0;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_backward(@builtin(global_invocation_id) id_6 : vec3<u32>)
{
    var _S425 : u32 = id_6.x;
    var _S426 : bool;
    if((_S425 >= (params_0.pass_0.width_0)))
    {
        _S426 = true;
    }
    else
    {
        _S426 = ((id_6.y) >= (params_0.pass_0.height_0));
    }
    if(_S426)
    {
        return;
    }
    var i_8 : u32 = id_6.y * params_0.pass_0.width_0 + _S425;
    if((params_0.lens_0.nc_0) == u32(0))
    {
        derivative_out_0[i_8] = vec4<f32>(0.0f);
        return;
    }
    var d_out_0 : vec3<f32> = derivative_in_0[i_8].xyz;
    var _S427 : vec2<u32> = id_6.xy;
    derivative_out_0[i_8] = vec4<f32>(dot(along_1(vec4<f32>(1.0f, 0.0f, 0.0f, 0.0f), _S427).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 1.0f, 0.0f, 0.0f), _S427).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 0.0f, 1.0f, 0.0f), _S427).xyz, d_out_0), dot(along_1(vec4<f32>(0.0f, 0.0f, 0.0f, 1.0f), _S427).xyz, d_out_0));
    return;
}

@compute
@workgroup_size(16, 16, 1)
fn lens_forward_diff(@builtin(global_invocation_id) id_7 : vec3<u32>)
{
    var _S428 : u32 = id_7.x;
    var _S429 : bool;
    if((_S428 >= (params_0.pass_0.width_0)))
    {
        _S429 = true;
    }
    else
    {
        _S429 = ((id_7.y) >= (params_0.pass_0.height_0));
    }
    if(_S429)
    {
        return;
    }
    var i_9 : u32 = id_7.y * params_0.pass_0.width_0 + _S428;
    if((params_0.lens_0.nc_0) == u32(0))
    {
        derivative_out_0[i_9] = vec4<f32>(0.0f);
        return;
    }
    derivative_out_0[i_9] = along_1(derivative_in_0[i_9], id_7.xy);
    return;
}

