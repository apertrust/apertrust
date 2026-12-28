# How the tools' controls map to darktable's parameters

Each processing tool's controls against darktable's module parameters, for the import of darktable's edits (decision 51). A tool and its controls are named by their English labels and ids (decision 136); the operation parameters stay darktable's, written `operation.parameter`.

## How to read this

- A row is one control and the darktable parameter it sets. "Same value" means the parameter holds what the control shows; otherwise the row gives a few probed pairs, `ours → darktable's`, which show a transfer such as AgX's pivot in EV. "Same value, shown inverted" means the parameter holds what the control stores, but its toggle shows the opposite.
- A choice has a row for each option, with the value its parameter takes: darktable's enum name where the operation's schema has one, its number otherwise.
- Under each table: the controls that move no operation parameter when set alone, the controls with only their default ported, and the parameters the tool holds with no control.

This file is generated from the real bindings by `crates/tools/tests/darktable_mapping.rs`: each control is set alone, off its default, on a colour raw, and the parameters `bind` then sets are read back, so a control that only moves a parameter together with another is not seen. A change to a tool's page shows as a change here. When a binding changes on purpose, regenerate it and review the diff:

```sh
APERTRUST_BLESS=1 cargo test -p apertrust-tools --test darktable_mapping
```

## Tools

- [Raw Black/White Point (`raw_black_white_point`) — darktable's rawprepare](#raw-blackwhite-point-raw_black_white_point--darktables-rawprepare)
- [Highlight Reconstruction (`highlight_reconstruction`) — darktable's highlights](#highlight-reconstruction-highlight_reconstruction--darktables-highlights)
- [Demosaic (`demosaic`) — darktable's demosaic](#demosaic-demosaic--darktables-demosaic)
- [Input Colour Profile (`input_colour_profile`) — darktable's colorin](#input-colour-profile-input_colour_profile--darktables-colorin)
- [Dynamic Range (`dynamic_range`) — darktable's agx, sigmoid](#dynamic-range-dynamic_range--darktables-agx-sigmoid)
- [Output Colour Profile (`output_colour_profile`) — darktable's colorout](#output-colour-profile-output_colour_profile--darktables-colorout)
- [White Balance (`white_balance`) — darktable's temperature](#white-balance-white_balance--darktables-temperature)
- [Lens Correction (`lens_correction`) — darktable's lens](#lens-correction-lens_correction--darktables-lens)
- [Rotate and Perspective (`rotate_and_perspective`) — darktable's ashift](#rotate-and-perspective-rotate_and_perspective--darktables-ashift)
- [Orientation (`orientation`) — darktable's flip](#orientation-orientation--darktables-flip)
- [Exposure (`exposure`) — darktable's exposure](#exposure-exposure--darktables-exposure)
- [Colour Calibration (`colour_calibration`) — darktable's channelmixerrgb](#colour-calibration-colour_calibration--darktables-channelmixerrgb)
- [Tone Equalizer (`tone_equalizer`) — darktable's toneequal](#tone-equalizer-tone_equalizer--darktables-toneequal)
- [Colour Balance (`colour_balance`) — darktable's colorbalancergb](#colour-balance-colour_balance--darktables-colorbalancergb)
- [Colour Equalizer (`colour_equalizer`) — darktable's colorequal](#colour-equalizer-colour_equalizer--darktables-colorequal)
- [Curves (`curves`) — darktable's rgbcurve](#curves-curves--darktables-rgbcurve)
- [Levels (`levels`) — darktable's rgblevels](#levels-levels--darktables-rgblevels)
- [Haze Removal (`haze_removal`) — darktable's hazeremoval](#haze-removal-haze_removal--darktables-hazeremoval)
- [Primaries (`primaries`) — darktable's primaries](#primaries-primaries--darktables-primaries)
- [Grain (`grain`) — darktable's grain](#grain-grain--darktables-grain)
- [Soften (`soften`) — darktable's soften](#soften-soften--darktables-soften)
- [Vignetting (`vignetting`) — darktable's vignette](#vignetting-vignetting--darktables-vignette)
- [Crop (`crop`) — darktable's crop](#crop-crop--darktables-crop)
- [Tones (`tones`) — no darktable module](#tones-tones--no-darktable-module)

### Raw Black/White Point (`raw_black_white_point`) — darktable's rawprepare

Operations: `rawprepare`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Black level 0 (`black_level_0`) | `rawprepare.raw_black_level_separate_0` | same value |
| Black level 1 (`black_level_1`) | `rawprepare.raw_black_level_separate_1` | same value |
| Black level 2 (`black_level_2`) | `rawprepare.raw_black_level_separate_2` | same value |
| Black level 3 (`black_level_3`) | `rawprepare.raw_black_level_separate_3` | same value |
| White point (`white_point`) | `rawprepare.raw_white_point` | same value |

Only their default ported: Flat field correction (`flat_field_correction`).

Fixed: `rawprepare.left`, `rawprepare.top`, `rawprepare.right`, `rawprepare.bottom`.

Owned, moved by no control probed alone: `rawprepare.flat_field`.

### Highlight Reconstruction (`highlight_reconstruction`) — darktable's highlights

Operations: `highlights`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Clipping threshold (`clipping_threshold`) | `highlights.clip` | same value |

Only their default ported: Method (`method`), Combine (`combine`), Candidating (`candidating`), Rebuild (`rebuild`), Strength (`strength`), Noise level (`noise_level`), Iterations (`iterations`), Inpaint a flat colour (`inpaint_flat_colour`), Diameter of reconstruction (`diameter_of_reconstruction`).

Owned, moved by no control probed alone: `highlights.mode`.

### Demosaic (`demosaic`) — darktable's demosaic

Operations: `demosaic`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Method (`method`) | `demosaic.demosaicing_method` | one of: |
| ↳ PPG (`ppg`) | | not ported |
| ↳ AMaZE (`amaze`) | | not ported |
| ↳ VNG4 (`vng4`) | | not ported |
| ↳ RCD (`rcd`) | | `rcd` |
| ↳ LMMSE (`lmmse`) | | not ported |
| ↳ RCD (dual) (`rcd_dual`) | | not ported |
| ↳ AMaZE (dual) (`amaze_dual`) | | not ported |
| ↳ Passthrough (monochrome) (`passthrough`) | | not ported |
| ↳ Photosite colour (debug) (`photosite_colour`) | | not ported |
| ↳ VNG (`vng`) | | not ported |
| ↳ Markesteijn 1-pass (`markesteijn_1_pass`) | | `markesteijn` |
| ↳ Markesteijn 3-pass (`markesteijn_3_pass`) | | not ported |
| ↳ Frequency domain chroma (`frequency_domain_chroma`) | | not ported |
| ↳ Markesteijn 3-pass (dual) (`markesteijn_3_pass_dual`) | | not ported |
| ↳ Passthrough (monochrome) (`passthrough_x_trans`) | | not ported |
| ↳ Photosite colour (debug) (`photosite_colour_x_trans`) | | not ported |
| ↳ Monochrome (`monochrome`) | | not ported |

Only their default ported: Dual threshold (`dual_threshold`), Edge threshold (`edge_threshold`), LMMSE refine (`lmmse_refine`), Colour smoothing (`colour_smoothing`), Match greens (`match_greens`), Capture sharpen (`capture_sharpen`), Iterations (`iterations`), Radius (`radius`), Contrast sensitivity (`contrast_sensitivity`), Corner boost (`corner_boost`), Sharp centre (`sharp_centre`).

Owned, moved by no control probed alone: `demosaic.green_eq`, `demosaic.median_thrs`, `demosaic.color_smoothing`, `demosaic.lmmse_refine`, `demosaic.dual_thrs`, `demosaic.cs_radius`, `demosaic.cs_thrs`, `demosaic.cs_boost`, `demosaic.cs_iter`, `demosaic.cs_center`, `demosaic.cs_enabled`.

### Input Colour Profile (`input_colour_profile`) — darktable's colorin

Operations: `colorin`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Input profile (`input_profile`) | `colorin.type` | one of: |
| ↳ Embedded matrix (`embedded_matrix`) | | `embedded_matrix` |
| ↳ Standard colour matrix (`standard_colour_matrix`) | | `standard_matrix` |
| ↳ sRGB (`srgb`) | | not ported |
| ↳ Adobe RGB (compatible) (`adobe_rgb`) | | not ported |
| ↳ Linear Rec709 RGB (`linear_rec709_rgb`) | | `lin_rec709` |
| ↳ Rec709 RGB (`rec709_rgb`) | | not ported |
| ↳ Linear Rec2020 RGB (`linear_rec2020_rgb`) | | `lin_rec2020` |
| ↳ PQ Rec2020 RGB (`pq_rec2020_rgb`) | | not ported |
| ↳ HLG Rec2020 RGB (`hlg_rec2020_rgb`) | | not ported |
| ↳ PQ P3 RGB (`pq_p3_rgb`) | | not ported |
| ↳ HLG P3 RGB (`hlg_p3_rgb`) | | not ported |
| ↳ Display P3 RGB (`display_p3_rgb`) | | not ported |
| ↳ Linear ProPhoto RGB (`linear_prophoto_rgb`) | | not ported |
| ↳ Linear XYZ (`linear_xyz`) | | not ported |
| ↳ Lab (`lab`) | | not ported |
| ↳ Linear infrared BGR (`linear_infrared_bgr`) | | not ported |
| ↳ BRG (for testing) (`brg`) | | not ported |
| Gamut clipping (`gamut_clipping`) | `colorin.normalize` | one of: |
| ↳ Off (`off`) | | `off` |
| ↳ sRGB (`srgb`) | | `srgb` |
| ↳ Adobe RGB (compatible) (`adobe_rgb`) | | `adobe_rgb` |
| ↳ Linear Rec709 RGB (`linear_rec709_rgb`) | | `lin_rec709` |
| ↳ Linear Rec2020 RGB (`linear_rec2020_rgb`) | | `lin_rec2020` |

Only their default ported: Working profile (`working_profile`).

Fixed: `colorin.intent`, `colorin.blue_mapping`.

Owned, moved by no control probed alone: `colorin.type_work`.

### Dynamic Range (`dynamic_range`) — darktable's agx, sigmoid

Operations: `agx`, `sigmoid`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| White point (`agx_white_point`) | `agx.curve_pivot_x` | 4.1 → 0.70922; 10 → 0.5; 16 → 0.384615 |
| White point (`agx_white_point`) | `agx.range_white_relative_ev` | same value |
| Black point (`agx_black_point`) | `agx.curve_pivot_x` | -16 → 0.711111; -4.1 → 0.386792 |
| Black point (`agx_black_point`) | `agx.range_black_relative_ev` | same value |
| Contrast (`agx_contrast`) | `agx.curve_contrast_around_pivot` | same value |
| Highlight roll-off (`agx_highlight_roll_off`) | `agx.curve_shoulder_power` | same value |
| Shadow roll-off (`agx_shadow_roll_off`) | `agx.curve_toe_power` | same value |
| Gain (`agx_gain`) | `agx.look_slope` | same value |
| Shadow lift (`agx_shadow_lift`) | `agx.look_lift` | same value |
| Brightness (`agx_brightness`) | `agx.look_brightness` | same value |
| Subject exposure (`agx_subject_exposure`) | `agx.curve_pivot_x` | -12 → 0; 12 → 1 |
| Subject brightness (`agx_subject_brightness`) | `agx.curve_pivot_y_linear_output` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Highlights start (`agx_highlights_start`) | `agx.curve_linear_ratio_above_pivot` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Shadows start (`agx_shadows_start`) | `agx.curve_linear_ratio_below_pivot` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Output white (`agx_output_white`) | `agx.curve_target_display_white_ratio` | 36 → 0.36; 60 → 0.6; 84 → 0.84 |
| Output black (`agx_output_black`) | `agx.curve_target_display_black_ratio` | 3 → 0.03; 7.5 → 0.075; 12 → 0.12 |
| Keep S-shape (`agx_keep_s_shape`) | `agx.auto_gamma` | same value |
| Curve gamma (`agx_curve_gamma`) | `agx.curve_gamma` | same value |
| Saturation (`agx_saturation`) | `agx.look_saturation` | 200 → 2; 500 → 5; 800 → 8 |
| Keep hues (`agx_keep_hues`) | `agx.look_original_hue_mix_ratio` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Colour adjustments (`agx_colour_adjustments`) | `agx.disable_primaries_adjustments` | same value, shown inverted |
| Red fade (`agx_red_fade`) | `agx.red_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Red hue shift (`agx_red_hue_shift`) | `agx.red_rotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Green fade (`agx_green_fade`) | `agx.green_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Green hue shift (`agx_green_hue_shift`) | `agx.green_rotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Blue fade (`agx_blue_fade`) | `agx.blue_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Blue hue shift (`agx_blue_hue_shift`) | `agx.blue_rotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Reverse all (`agx_reverse_all`) | `agx.completely_reverse_primaries` | same value |
| Restore all (`agx_restore_all`) | `agx.master_outset_ratio` | 40 → 0.4; 160 → 1.6 |
| Hue back all (`agx_hue_back_all`) | `agx.master_unrotation_ratio` | 40 → 0.4; 100 → 1; 160 → 1.6 |
| Red restore (`agx_red_restore`) | `agx.red_outset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Red hue back (`agx_red_hue_back`) | `agx.red_unrotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Green restore (`agx_green_restore`) | `agx.green_outset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Green hue back (`agx_green_hue_back`) | `agx.green_unrotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Blue restore (`agx_blue_restore`) | `agx.blue_outset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Blue hue back (`agx_blue_hue_back`) | `agx.blue_unrotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Base primaries (`agx_base_primaries`) | `agx.base_primaries` | one of: |
| ↳ Export profile (`export_profile`) | | not ported |
| ↳ Working profile (`working_profile`) | | `working_profile` |
| ↳ Rec2020 (`rec2020`) | | `rec2020` |
| ↳ Display P3 (`display_p3`) | | `display_p3` |
| ↳ Adobe RGB (compatible) (`adobe_rgb`) | | `adobe_rgb` |
| ↳ sRGB (`srgb`) | | `srgb` |
| Contrast (`sigmoid_contrast`) | `sigmoid.middle_grey_contrast` | same value |
| Contrast balance (`sigmoid_contrast_balance`) | `sigmoid.contrast_skewness` | same value |
| Bright colours (`sigmoid_bright_colours`) | `sigmoid.color_processing` | one of: |
| ↳ Fade to white (`fade_to_white`) | | `per_channel` |
| ↳ Keep colour (`keep_colour`) | | `rgb_ratio` |
| Keep hues (`sigmoid_keep_hues`) | `sigmoid.hue_preservation` | same value |
| Red fade (`sigmoid_red_fade`) | `sigmoid.red_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Red hue shift (`sigmoid_red_hue_shift`) | `sigmoid.red_rotation` | -14 → -0.244346; 14 → 0.244346 |
| Green fade (`sigmoid_green_fade`) | `sigmoid.green_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Green hue shift (`sigmoid_green_hue_shift`) | `sigmoid.green_rotation` | -14 → -0.244346; 14 → 0.244346 |
| Blue fade (`sigmoid_blue_fade`) | `sigmoid.blue_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Blue hue shift (`sigmoid_blue_hue_shift`) | `sigmoid.blue_rotation` | -14 → -0.244346; 14 → 0.244346 |
| Restore (`sigmoid_restore`) | `sigmoid.purity` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Base primaries (`sigmoid_base_primaries`) | `sigmoid.base_primaries` | one of: |
| ↳ Working profile (`working_profile`) | | `working_profile` |
| ↳ Rec2020 (`rec2020`) | | `rec2020` |
| ↳ Display P3 (`display_p3`) | | `display_p3` |
| ↳ Adobe RGB (compatible) (`adobe_rgb`) | | `adobe_rgb` |
| ↳ sRGB (`srgb`) | | `srgb` |
| Output white (`sigmoid_output_white`) | `sigmoid.display_white_target` | same value |
| Output black (`sigmoid_output_black`) | `sigmoid.display_black_target` | same value |

Moving no operation parameter when set alone: Method (`method`), Fit margin (`agx_fit_margin`).

### Output Colour Profile (`output_colour_profile`) — darktable's colorout

Operations: `colorout`.

| Control | darktable parameter | Value |
| --- | --- | --- |

Only their default ported: Export profile (`export_profile`).

Fixed: `colorout.intent`.

Owned, moved by no control probed alone: `colorout.type`.

### White Balance (`white_balance`) — darktable's temperature

Operations: `temperature`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Red (`red`) | `temperature.red` | same value |
| Green (`green`) | `temperature.green` | same value |
| Blue (`blue`) | `temperature.blue` | same value |
| Light (`light`) | `temperature.preset` | one of: |
| ↳ As shot (`as_shot`) | | `as_shot` |
| ↳ Pick an area… (`picked_area`) | | `spot` |
| ↳ Custom (`custom`) | | `user` |
| ↳ Calibration reference (`calibration_reference`) | | `d65` |
| ↳ Unknown (`unknown`) | | not ported |
| ↳ the camera's presets (darktable's `wb_presets.json`, by the photo's camera) | | `camera`, with the preset's coefficients in `red`, `green`, `blue` |
| Prepare for Colour Calibration (`prepare_for_colour_calibration`) | `temperature.late_correction` | same value |

Views, stored as the controls above: Temperature, Tint (over `red`, `green`, `blue`).

Only their default ported: Emerald (`emerald`).

Owned, moved by no control probed alone: `temperature.various`.

### Lens Correction (`lens_correction`) — darktable's lens

Operations: `lens`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Correction method (`method`) | `lens.method` | one of: |
| ↳ Embedded metadata (`embedded_metadata`) | | `embedded_metadata` |
| ↳ Lensfun database (`lensfun_database`) | | not ported |
| ↳ Only manual vignette (`only_manual_vignette`) | | `only_vignette` |
| Corrections (`corrections`) | `lens.modify_flags` | one of: |
| ↳ None (`none`) | | `none` |
| ↳ All (`all`) | | `all` |
| ↳ Distortion & TCA (`distortion_and_tca`) | | `distortion_tca` |
| ↳ Distortion & vignetting (`distortion_and_vignetting`) | | `distortion_vignetting` |
| ↳ TCA & vignetting (`tca_and_vignetting`) | | `tca_vignetting` |
| ↳ Only distortion (`only_distortion`) | | `distortion` |
| ↳ Only TCA (`only_tca`) | | `tca` |
| ↳ Only vignetting (`only_vignetting`) | | `vignetting` |
| Distortion (`distortion`) | `lens.cor_dist_ft` | same value |
| Vignetting (`vignetting`) | `lens.cor_vig_ft` | same value |
| TCA red (`fine_tune_tca_red`) | `lens.cor_ca_r_ft` | same value |
| TCA blue (`fine_tune_tca_blue`) | `lens.cor_ca_b_ft` | same value |
| Image scale (`image_scale`) | `lens.scale_md` | same value |
| Camera model (`camera_model`) | `lens.camera` | same value |
| Lens model (`lens_model`) | `lens.lens` | same value |
| Crop factor (`crop_factor`) | `lens.crop` | same value |
| Focal length (`focal_length`) | `lens.focal` | same value |
| Aperture (`aperture`) | `lens.aperture` | same value |
| Distance (`distance`) | `lens.distance` | same value |
| Target geometry (`target_geometry`) | `lens.target_geom` | one of: |
| ↳ Rectilinear (`rectilinear`) | | `rectilinear` |
| ↳ Fisheye (`fisheye`) | | `fisheye` |
| ↳ Panoramic (`panoramic`) | | `panoramic` |
| ↳ Equirectangular (`equirectangular`) | | `equirectangular` |
| ↳ Orthographic (`orthographic`) | | `orthographic` |
| ↳ Stereographic (`stereographic`) | | `stereographic` |
| ↳ Equisolid angle (`equisolid_angle`) | | `equisolid` |
| ↳ Thoby fisheye (`thoby_fisheye`) | | `thoby` |
| Scale (`scale`) | `lens.scale` | same value |
| Mode (`mode`) | `lens.inverse` | one of: |
| ↳ Correct (`correct`) | | `correct` |
| ↳ Distort (`distort`) | | `distort` |
| TCA override (`tca_override`) | `lens.tca_override` | same value |
| TCA red (`tca_red`) | `lens.tca_r` | same value |
| TCA blue (`tca_blue`) | `lens.tca_b` | same value |
| Strength (`strength`) | `lens.v_strength` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Radius (`radius`) | `lens.v_radius` | 20 → 0.2; 80 → 0.8 |
| Steepness (`steepness`) | `lens.v_steepness` | 20 → 0.2; 80 → 0.8 |

### Rotate and Perspective (`rotate_and_perspective`) — darktable's ashift

Operations: `ashift`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Rotation (`rotation`) | `ashift.rotation` | -110 → 110; 110 → -110 |
| Lens shift (vertical) (`lens_shift_vertical`) | `ashift.lensshift_v` | same value |
| Lens shift (horizontal) (`lens_shift_horizontal`) | `ashift.lensshift_h` | same value |
| Shear (`shear`) | `ashift.shear` | same value |
| Lens model (`lens_model`) | `ashift.mode` | one of: |
| ↳ Generic (`generic`) | | `generic` |
| ↳ Specific (`specific`) | | `specific` |
| Focal length (`focal_length`) | `ashift.f_length` | same value |
| Crop factor (`crop_factor`) | `ashift.crop_factor` | same value |
| Aspect adjust (`aspect_adjust`) | `ashift.aspect` | same value |
| Left edge (`left_edge`) | `ashift.cl` | same value |
| Right edge (`right_edge`) | `ashift.cr` | same value |
| Top edge (`top_edge`) | `ashift.ct` | same value |
| Bottom edge (`bottom_edge`) | `ashift.cb` | same value |

Moving no operation parameter when set alone: Automatic cropping (`automatic_cropping`).

Fixed: `ashift.orthocorr`.

### Orientation (`orientation`) — darktable's flip

Operations: `flip`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Transform (`transform`) | `flip.orientation` | one of: |
| ↳ Autodetect (`autodetect`) | | `auto` |
| ↳ No rotation (`no_rotation`) | | `none` |
| ↳ Flip vertically (`flip_vertically`) | | `flip_vertically` |
| ↳ Flip horizontally (`flip_horizontally`) | | `flip_horizontally` |
| ↳ Rotate 180° (`rotate_180`) | | `rotate_180` |
| ↳ Transpose (`transpose`) | | `transpose` |
| ↳ Rotate −90° (`rotate_minus_90`) | | `rotate_cw_90` |
| ↳ Rotate 90° (`rotate_90`) | | `rotate_ccw_90` |
| ↳ Transverse (`transverse`) | | `transverse` |

### Exposure (`exposure`) — darktable's exposure

Operations: `exposure`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Mode (`mode`) | `exposure.mode` | one of: |
| ↳ Manual (`manual`) | | `manual` |
| ↳ Automatic (`automatic`) | | `automatic` |
| Undo exposure compensation (`undo_exposure_compensation`) | `exposure.compensate_exposure_bias` | same value |
| Undo highlight protection (`undo_highlight_protection`) | `exposure.compensate_hilite_pres` | same value |
| Exposure (`exposure`) | `exposure.exposure` | same value |
| Meter at (`meter_at`) | `exposure.deflicker_percentile` | same value |
| Place at (`place_at`) | `exposure.deflicker_target_level` | same value |
| Black level correction (`black_level_correction`) | `exposure.black` | -0.6 → -0.600244; 0.6 → 0.599756 |

### Colour Calibration (`colour_calibration`) — darktable's channelmixerrgb

Operations: `channelmixerrgb`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Method (`method`) | `channelmixerrgb.adaptation` | one of: |
| ↳ Best (CAT16) (`best`) | | `cat16` |
| ↳ Classic (Bradford) (`classic`) | | `linear_bradford` |
| ↳ Original (Bradford) (`original`) | | `full_bradford` |
| ↳ Simple (XYZ) (`simple`) | | `xyz` |
| ↳ None (`none`) | | `rgb` |
| Light (`light`) | `channelmixerrgb.illuminant` | one of: |
| ↳ No correction (D50) (`no_correction`) | | `pipe` |
| ↳ Tungsten (`tungsten`) | | `a` |
| ↳ Daylight (`daylight`) | | `d` |
| ↳ Equal energy (`equal_energy`) | | `e` |
| ↳ Fluorescent (`fluorescent`) | | `f` |
| ↳ LED (LED light) (`led`) | | `led` |
| ↳ Black body (`black_body`) | | `bb` |
| ↳ Custom (`custom`) | | `custom` |
| ↳ As shot (`as_shot`) | | `camera` |
| ↳ From White Balance (`from_white_balance`) | | `from_wb` |
| Fluorescent type (`fluorescent_type`) | `channelmixerrgb.illum_fluo` | one of: |
| ↳ F1 (Daylight 6430 K) – medium CRI (`f1`) | | `f1` |
| ↳ F2 (Cool White 4230 K) – medium CRI (`f2`) | | `f2` |
| ↳ F3 (White 3450 K) – medium CRI (`f3`) | | `f3` |
| ↳ F4 (Warm White 2940 K) – medium CRI (`f4`) | | `f4` |
| ↳ F5 (Daylight 6350 K) – medium CRI (`f5`) | | `f5` |
| ↳ F6 (Lite White 4150 K) – medium CRI (`f6`) | | `f6` |
| ↳ F7 (D65 simulator 6500 K) – high CRI (`f7`) | | `f7` |
| ↳ F8 (D50 simulator 5000 K) – high CRI (`f8`) | | `f8` |
| ↳ F9 (Cool White Deluxe 4150 K) – high CRI (`f9`) | | `f9` |
| ↳ F10 (Tuned RGB 5000 K) – low CRI (`f10`) | | `f10` |
| ↳ F11 (Tuned RGB 4000 K) – low CRI (`f11`) | | `f11` |
| ↳ F12 (Tuned RGB 3000 K) – low CRI (`f12`) | | `f12` |
| LED type (`led_type`) | `channelmixerrgb.illum_led` | one of: |
| ↳ B1 (Blue 2733 K) (`b1`) | | `b1` |
| ↳ B2 (Blue 2998 K) (`b2`) | | `b2` |
| ↳ B3 (Blue 4103 K) (`b3`) | | `b3` |
| ↳ B4 (Blue 5109 K) (`b4`) | | `b4` |
| ↳ B5 (Blue 6598 K) (`b5`) | | `b5` |
| ↳ BH1 (Blue-Red hybrid 2851 K) (`bh1`) | | `bh1` |
| ↳ RGB1 (RGB 2840 K) (`rgb1`) | | `rgb1` |
| ↳ V1 (Violet 2724 K) (`v1`) | | `v1` |
| ↳ V2 (Violet 4070 K) (`v2`) | | `v2` |
| Temperature (`temperature`) | `channelmixerrgb.temperature` | same value |
| x (`x`) | `channelmixerrgb.x` | same value |
| y (`y`) | `channelmixerrgb.y` | same value |
| Gamut compression (`gamut_compression`) | `channelmixerrgb.gamut` | same value |
| Clip out-of-range colours (`clip_out_of_range_colours`) | `channelmixerrgb.clip` | same value |
| From red (`red_from_red`) | `channelmixerrgb.red_0` | same value |
| From green (`red_from_green`) | `channelmixerrgb.red_1` | same value |
| From blue (`red_from_blue`) | `channelmixerrgb.red_2` | same value |
| Balanced (`red_balanced`) | `channelmixerrgb.normalize_R` | same value |
| From red (`green_from_red`) | `channelmixerrgb.green_0` | same value |
| From green (`green_from_green`) | `channelmixerrgb.green_1` | same value |
| From blue (`green_from_blue`) | `channelmixerrgb.green_2` | same value |
| Balanced (`green_balanced`) | `channelmixerrgb.normalize_G` | same value |
| From red (`blue_from_red`) | `channelmixerrgb.blue_0` | same value |
| From green (`blue_from_green`) | `channelmixerrgb.blue_1` | same value |
| From blue (`blue_from_blue`) | `channelmixerrgb.blue_2` | same value |
| Balanced (`blue_balanced`) | `channelmixerrgb.normalize_B` | same value |
| Red (`colourfulness_red`) | `channelmixerrgb.saturation_0` | same value |
| Green (`colourfulness_green`) | `channelmixerrgb.saturation_1` | same value |
| Blue (`colourfulness_blue`) | `channelmixerrgb.saturation_2` | same value |
| Balanced (`colourfulness_balanced`) | `channelmixerrgb.normalize_sat` | same value |
| Red (`brightness_red`) | `channelmixerrgb.lightness_0` | same value |
| Green (`brightness_green`) | `channelmixerrgb.lightness_1` | same value |
| Blue (`brightness_blue`) | `channelmixerrgb.lightness_2` | same value |
| Balanced (`brightness_balanced`) | `channelmixerrgb.normalize_light` | same value |
| Red (`black_and_white_red`) | `channelmixerrgb.grey_0` | same value |
| Green (`black_and_white_green`) | `channelmixerrgb.grey_1` | same value |
| Blue (`black_and_white_blue`) | `channelmixerrgb.grey_2` | same value |
| Balanced (`black_and_white_balanced`) | `channelmixerrgb.normalize_grey` | same value |

Views, stored as the controls above: Hue, Chroma (over `x`, `y`).

Fixed: `channelmixerrgb.version`, `channelmixerrgb.checker_box_set`, `channelmixerrgb.checker_box_0`, `channelmixerrgb.checker_box_1`, `channelmixerrgb.checker_box_2`, `channelmixerrgb.checker_box_3`, `channelmixerrgb.checker_box_4`, `channelmixerrgb.checker_box_5`, `channelmixerrgb.checker_box_6`, `channelmixerrgb.checker_box_7`.

### Tone Equalizer (`tone_equalizer`) — darktable's toneequal

Operations: `toneequal`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| −8 EV (`ev_minus_8`) | `toneequal.noise` | same value |
| −7 EV (`ev_minus_7`) | `toneequal.ultra_deep_blacks` | same value |
| −6 EV (`ev_minus_6`) | `toneequal.deep_blacks` | same value |
| −5 EV (`ev_minus_5`) | `toneequal.blacks` | same value |
| −4 EV (`ev_minus_4`) | `toneequal.shadows` | same value |
| −3 EV (`ev_minus_3`) | `toneequal.midtones` | same value |
| −2 EV (`ev_minus_2`) | `toneequal.highlights` | same value |
| −1 EV (`ev_minus_1`) | `toneequal.whites` | same value |
| +0 EV (`ev_0`) | `toneequal.speculars` | same value |
| Curve smoothing (`curve_smoothing`) | `toneequal.smoothing` | -1.5 → 0.840896; -0.33 → 1.261377; 0.87 → 1.911891 |
| Zone shift (`zone_shift`) | `toneequal.exposure_boost` | same value |
| Zone spread (`zone_spread`) | `toneequal.contrast_boost` | same value |
| Brightness from (`brightness_from`) | `toneequal.method` | one of: |
| ↳ RGB average (`rgb_average`) | | `rgb_average` |
| ↳ HSL lightness (`hsl_lightness`) | | `hsl_lightness` |
| ↳ HSV value / RGB max (`hsv_value_rgb_max`) | | `hsv_value` |
| ↳ RGB sum (`rgb_sum`) | | `rgb_sum` |
| ↳ RGB euclidean norm (`rgb_euclidean_norm`) | | `rgb_euclidean_norm` |
| ↳ RGB power norm (`rgb_power_norm`) | | `rgb_power_norm` |
| ↳ RGB geometric mean (`rgb_geometric_mean`) | | `rgb_geometric_mean` |
| Preserve details (`preserve_details`) | `toneequal.details` | one of: |
| ↳ Off (`off`) | | `none` |
| ↳ Half (`half`) | | `averaged_eigf` |
| ↳ Full (`full`) | | `eigf` |
| ↳ Half, guided (`half_guided`) | | not ported |
| ↳ Full, guided (`full_guided`) | | not ported |
| Smoothing passes (`smoothing_passes`) | `toneequal.iterations` | 4.8 → 5; 11 → 11; 16 → 16 |
| Smoothing size (`smoothing_size`) | `toneequal.blending` | same value |
| Follow edges (`follow_edges`) | `toneequal.feathering` | same value |
| Zone steps (`zone_steps`) | `toneequal.quantization` | same value |

### Colour Balance (`colour_balance`) — darktable's colorbalancergb

Operations: `colorbalancergb`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Hue shift (`hue_shift`) | `colorbalancergb.hue_angle` | same value |
| Vibrance (`vibrance`) | `colorbalancergb.vibrance` | -60 → -0.6; 60 → 0.6 |
| Contrast (`contrast`) | `colorbalancergb.contrast` | -60 → -0.6; 60 → 0.6 |
| Chroma (`chroma`) | `colorbalancergb.chroma_global` | -60 → -0.6; 60 → 0.6 |
| Shadows (`chroma_shadows`) | `colorbalancergb.chroma_shadows` | -60 → -0.6; 60 → 0.6 |
| Mid-tones (`chroma_mid_tones`) | `colorbalancergb.chroma_midtones` | -60 → -0.6; 60 → 0.6 |
| Highlights (`chroma_highlights`) | `colorbalancergb.chroma_highlights` | -60 → -0.6; 60 → 0.6 |
| Saturation (`saturation`) | `colorbalancergb.saturation_global` | -60 → -0.6; 60 → 0.6 |
| Shadows (`saturation_shadows`) | `colorbalancergb.saturation_shadows` | -60 → -0.6; 60 → 0.6 |
| Mid-tones (`saturation_mid_tones`) | `colorbalancergb.saturation_midtones` | -60 → -0.6; 60 → 0.6 |
| Highlights (`saturation_highlights`) | `colorbalancergb.saturation_highlights` | -60 → -0.6; 60 → 0.6 |
| Brightness (`brightness`) | `colorbalancergb.brilliance_global` | -60 → -0.6; 60 → 0.6 |
| Shadows (`brightness_shadows`) | `colorbalancergb.brilliance_shadows` | -60 → -0.6; 60 → 0.6 |
| Mid-tones (`brightness_mid_tones`) | `colorbalancergb.brilliance_midtones` | -60 → -0.6; 60 → 0.6 |
| Highlights (`brightness_highlights`) | `colorbalancergb.brilliance_highlights` | -60 → -0.6; 60 → 0.6 |
| Luminance (`global_luminance`) | `colorbalancergb.global_Y` | -60 → -0.6; 60 → 0.6 |
| Hue (`global_hue`) | `colorbalancergb.global_H` | same value |
| Chroma (`global_chroma`) | `colorbalancergb.global_C` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Luminance (`shadows_luminance`) | `colorbalancergb.shadows_Y` | -60 → -0.6; 60 → 0.6 |
| Hue (`shadows_hue`) | `colorbalancergb.shadows_H` | same value |
| Chroma (`shadows_chroma`) | `colorbalancergb.shadows_C` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Luminance (`highlights_luminance`) | `colorbalancergb.highlights_Y` | -60 → -0.6; 60 → 0.6 |
| Hue (`highlights_hue`) | `colorbalancergb.highlights_H` | same value |
| Chroma (`highlights_chroma`) | `colorbalancergb.highlights_C` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Luminance (`mid_tones_luminance`) | `colorbalancergb.midtones_Y` | -60 → -0.6; 60 → 0.6 |
| Hue (`mid_tones_hue`) | `colorbalancergb.midtones_H` | same value |
| Chroma (`mid_tones_chroma`) | `colorbalancergb.midtones_C` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Saturation formula (`saturation_formula`) | `colorbalancergb.saturation_formula` | one of: |
| ↳ JzAzBz (2021) (`jzazbz`) | | `jzazbz` |
| ↳ UCS 22 (`ucs_22`) | | `ucs` |
| Shadows fall-off (`shadows_fall_off`) | `colorbalancergb.shadows_weight` | 60 → 0.6; 150 → 1.5; 240 → 2.4 |
| Mid-tones centre (`mid_tones_centre`) | `colorbalancergb.mask_grey_fulcrum` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Highlights fall-off (`highlights_fall_off`) | `colorbalancergb.highlights_weight` | 60 → 0.6; 150 → 1.5; 240 → 2.4 |
| White point (`white_point`) | `colorbalancergb.white_fulcrum` | same value |
| Contrast pivot (`contrast_pivot`) | `colorbalancergb.grey_fulcrum` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |

### Colour Equalizer (`colour_equalizer`) — darktable's colorequal

Operations: `colorequal`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Red (`red_hue`) | `colorequal.hue_red` | same value |
| Orange (`orange_hue`) | `colorequal.hue_orange` | same value |
| Yellow (`yellow_hue`) | `colorequal.hue_yellow` | same value |
| Green (`green_hue`) | `colorequal.hue_green` | same value |
| Cyan (`cyan_hue`) | `colorequal.hue_cyan` | same value |
| Blue (`blue_hue`) | `colorequal.hue_blue` | same value |
| Purple (`purple_hue`) | `colorequal.hue_lavender` | same value |
| Magenta (`magenta_hue`) | `colorequal.hue_magenta` | same value |
| Red (`red_saturation`) | `colorequal.sat_red` | -60 → 0.4; 60 → 1.6 |
| Orange (`orange_saturation`) | `colorequal.sat_orange` | -60 → 0.4; 60 → 1.6 |
| Yellow (`yellow_saturation`) | `colorequal.sat_yellow` | -60 → 0.4; 60 → 1.6 |
| Green (`green_saturation`) | `colorequal.sat_green` | -60 → 0.4; 60 → 1.6 |
| Cyan (`cyan_saturation`) | `colorequal.sat_cyan` | -60 → 0.4; 60 → 1.6 |
| Blue (`blue_saturation`) | `colorequal.sat_blue` | -60 → 0.4; 60 → 1.6 |
| Purple (`purple_saturation`) | `colorequal.sat_lavender` | -60 → 0.4; 60 → 1.6 |
| Magenta (`magenta_saturation`) | `colorequal.sat_magenta` | -60 → 0.4; 60 → 1.6 |
| Red (`red_lightness`) | `colorequal.bright_red` | -60 → 0.4; 60 → 1.6 |
| Orange (`orange_lightness`) | `colorequal.bright_orange` | -60 → 0.4; 60 → 1.6 |
| Yellow (`yellow_lightness`) | `colorequal.bright_yellow` | -60 → 0.4; 60 → 1.6 |
| Green (`green_lightness`) | `colorequal.bright_green` | -60 → 0.4; 60 → 1.6 |
| Cyan (`cyan_lightness`) | `colorequal.bright_cyan` | -60 → 0.4; 60 → 1.6 |
| Blue (`blue_lightness`) | `colorequal.bright_blue` | -60 → 0.4; 60 → 1.6 |
| Purple (`purple_lightness`) | `colorequal.bright_lavender` | -60 → 0.4; 60 → 1.6 |
| Magenta (`magenta_lightness`) | `colorequal.bright_magenta` | -60 → 0.4; 60 → 1.6 |
| Range shift (`range_shift`) | `colorequal.hue_shift` | same value |
| White point (`white_point`) | `colorequal.white_level` | same value |
| Curve smoothing (`curve_smoothing`) | `colorequal.smoothing_hue` | same value |
| Follow colour areas (`follow_colour_areas`) | `colorequal.use_filter` | same value |
| Hue radius (`hue_radius`) | `colorequal.chroma_size` | same value |
| Saturation threshold (`saturation_threshold`) | `colorequal.threshold` | 6 → 0.06; 15 → 0.15; 24 → 0.24 |
| Threshold sharpness (`threshold_sharpness`) | `colorequal.contrast` | same value |
| Effect radius (`effect_radius`) | `colorequal.param_size` | same value |

### Curves (`curves`) — darktable's rgbcurve

Operations: `rgbcurve`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Luma (`luma`) | `rgbcurve.curve_nodes_0_1_x` | from the points, see the tool's page |
| Luma (`luma`) | `rgbcurve.curve_nodes_0_1_y` | from the points, see the tool's page |
| Luma (`luma`) | `rgbcurve.curve_nodes_0_2_x` | from the points, see the tool's page |
| Luma (`luma`) | `rgbcurve.curve_nodes_0_2_y` | from the points, see the tool's page |
| Luma (`luma`) | `rgbcurve.curve_num_nodes_0` | from the points, see the tool's page |
| RGB (`rgb`) | `rgbcurve.curve_nodes_0_1_x` of instance 1 | from the points, see the tool's page |
| RGB (`rgb`) | `rgbcurve.curve_nodes_0_1_y` of instance 1 | from the points, see the tool's page |
| RGB (`rgb`) | `rgbcurve.curve_nodes_0_2_x` of instance 1 | from the points, see the tool's page |
| RGB (`rgb`) | `rgbcurve.curve_nodes_0_2_y` of instance 1 | from the points, see the tool's page |
| RGB (`rgb`) | `rgbcurve.curve_num_nodes_0` of instance 1 | from the points, see the tool's page |
| RGB (`rgb`) | `rgbcurve.preserve_colors` of instance 1 | from the points, see the tool's page |
| Red (`red`) | `rgbcurve.curve_autoscale` of instance 2 | from the points, see the tool's page |
| Red (`red`) | `rgbcurve.curve_nodes_0_1_x` of instance 2 | from the points, see the tool's page |
| Red (`red`) | `rgbcurve.curve_nodes_0_1_y` of instance 2 | from the points, see the tool's page |
| Red (`red`) | `rgbcurve.curve_nodes_0_2_x` of instance 2 | from the points, see the tool's page |
| Red (`red`) | `rgbcurve.curve_nodes_0_2_y` of instance 2 | from the points, see the tool's page |
| Red (`red`) | `rgbcurve.curve_num_nodes_0` of instance 2 | from the points, see the tool's page |
| Green (`green`) | `rgbcurve.curve_autoscale` of instance 2 | from the points, see the tool's page |
| Green (`green`) | `rgbcurve.curve_nodes_1_1_x` of instance 2 | from the points, see the tool's page |
| Green (`green`) | `rgbcurve.curve_nodes_1_1_y` of instance 2 | from the points, see the tool's page |
| Green (`green`) | `rgbcurve.curve_nodes_1_2_x` of instance 2 | from the points, see the tool's page |
| Green (`green`) | `rgbcurve.curve_nodes_1_2_y` of instance 2 | from the points, see the tool's page |
| Green (`green`) | `rgbcurve.curve_num_nodes_1` of instance 2 | from the points, see the tool's page |
| Blue (`blue`) | `rgbcurve.curve_autoscale` of instance 2 | from the points, see the tool's page |
| Blue (`blue`) | `rgbcurve.curve_nodes_2_1_x` of instance 2 | from the points, see the tool's page |
| Blue (`blue`) | `rgbcurve.curve_nodes_2_1_y` of instance 2 | from the points, see the tool's page |
| Blue (`blue`) | `rgbcurve.curve_nodes_2_2_x` of instance 2 | from the points, see the tool's page |
| Blue (`blue`) | `rgbcurve.curve_nodes_2_2_y` of instance 2 | from the points, see the tool's page |
| Blue (`blue`) | `rgbcurve.curve_num_nodes_2` of instance 2 | from the points, see the tool's page |
| Curve shape (`luma_curve_shape`) | `rgbcurve.curve_type_0` | one of: |
| ↳ Smooth (`smooth`) | | `cubic_spline` |
| ↳ Balanced (`balanced`) | | `catmull_rom` |
| ↳ No overshoot (`no_overshoot`) | | `monotone_hermite` |
| Curve shape (`rgb_curve_shape`) | `rgbcurve.curve_type_0` of instance 1, `rgbcurve.preserve_colors` of instance 1 | one of: |
| ↳ Smooth (`smooth`) | | `rgbcurve.curve_type_0` of instance 1 = `cubic_spline`; `rgbcurve.preserve_colors` of instance 1 = `none` |
| ↳ Balanced (`balanced`) | | `rgbcurve.curve_type_0` of instance 1 = `catmull_rom`; `rgbcurve.preserve_colors` of instance 1 = `none` |
| ↳ No overshoot (`no_overshoot`) | | `rgbcurve.curve_type_0` of instance 1 = `monotone_hermite`; `rgbcurve.preserve_colors` of instance 1 = `luminance` |
| Curve shape (`red_curve_shape`) | `rgbcurve.curve_autoscale` of instance 2, `rgbcurve.curve_type_0` of instance 2 | one of: |
| ↳ Smooth (`smooth`) | | `rgbcurve.curve_autoscale` of instance 2 = `independent_channels`; `rgbcurve.curve_type_0` of instance 2 = `cubic_spline` |
| ↳ Balanced (`balanced`) | | `rgbcurve.curve_autoscale` of instance 2 = `independent_channels`; `rgbcurve.curve_type_0` of instance 2 = `catmull_rom` |
| ↳ No overshoot (`no_overshoot`) | | `rgbcurve.curve_autoscale` of instance 2 = `linked_channels`; `rgbcurve.curve_type_0` of instance 2 = `monotone_hermite` |
| Curve shape (`green_curve_shape`) | `rgbcurve.curve_autoscale` of instance 2, `rgbcurve.curve_type_1` of instance 2 | one of: |
| ↳ Smooth (`smooth`) | | `rgbcurve.curve_autoscale` of instance 2 = `independent_channels`; `rgbcurve.curve_type_1` of instance 2 = `cubic_spline` |
| ↳ Balanced (`balanced`) | | `rgbcurve.curve_autoscale` of instance 2 = `independent_channels`; `rgbcurve.curve_type_1` of instance 2 = `catmull_rom` |
| ↳ No overshoot (`no_overshoot`) | | `rgbcurve.curve_autoscale` of instance 2 = `linked_channels`; `rgbcurve.curve_type_1` of instance 2 = `monotone_hermite` |
| Curve shape (`blue_curve_shape`) | `rgbcurve.curve_autoscale` of instance 2, `rgbcurve.curve_type_2` of instance 2 | one of: |
| ↳ Smooth (`smooth`) | | `rgbcurve.curve_autoscale` of instance 2 = `independent_channels`; `rgbcurve.curve_type_2` of instance 2 = `cubic_spline` |
| ↳ Balanced (`balanced`) | | `rgbcurve.curve_autoscale` of instance 2 = `independent_channels`; `rgbcurve.curve_type_2` of instance 2 = `catmull_rom` |
| ↳ No overshoot (`no_overshoot`) | | `rgbcurve.curve_autoscale` of instance 2 = `linked_channels`; `rgbcurve.curve_type_2` of instance 2 = `monotone_hermite` |
| Middle grey in the centre (`luma_middle_grey_in_centre`) | `rgbcurve.compensate_middle_grey` | same value |
| Middle grey in the centre (`rgb_middle_grey_in_centre`) | `rgbcurve.compensate_middle_grey` of instance 1 | same value |
| Middle grey in the centre (`rgb_middle_grey_in_centre`) | `rgbcurve.preserve_colors` of instance 1 | false → `luminance`; true → `none` |
| Middle grey in the centre (`channels_middle_grey_in_centre`) | `rgbcurve.compensate_middle_grey` of instance 2 | same value |
| Middle grey in the centre (`channels_middle_grey_in_centre`) | `rgbcurve.curve_autoscale` of instance 2 | false → `linked_channels`; true → `independent_channels` |
| Preserve colours (`preserve_colours`) | `rgbcurve.preserve_colors` | one of: |
| ↳ Luminance (`luminance`) | | `luminance` |
| ↳ Max RGB (`max_rgb`) | | `max_rgb` |
| ↳ Average RGB (`average_rgb`) | | `average_rgb` |
| ↳ Sum RGB (`sum_rgb`) | | `sum_rgb` |
| ↳ Norm RGB (`norm_rgb`) | | `norm_rgb` |
| ↳ Basic power (`basic_power`) | | `basic_power` |

Moving no operation parameter when set alone: Works on (`works_on`).

Owned, moved by no control probed alone: `rgbcurve.curve_nodes_0_0_x`, `rgbcurve.curve_nodes_0_0_y`, `rgbcurve.curve_nodes_0_3_x`, `rgbcurve.curve_nodes_0_3_y`, `rgbcurve.curve_nodes_0_4_x`, `rgbcurve.curve_nodes_0_4_y`, `rgbcurve.curve_nodes_0_5_x`, `rgbcurve.curve_nodes_0_5_y`, `rgbcurve.curve_nodes_0_6_x`, `rgbcurve.curve_nodes_0_6_y`, `rgbcurve.curve_nodes_0_7_x`, `rgbcurve.curve_nodes_0_7_y`, `rgbcurve.curve_nodes_0_8_x`, `rgbcurve.curve_nodes_0_8_y`, `rgbcurve.curve_nodes_0_9_x`, `rgbcurve.curve_nodes_0_9_y`, `rgbcurve.curve_nodes_0_10_x`, `rgbcurve.curve_nodes_0_10_y`, `rgbcurve.curve_nodes_0_11_x`, `rgbcurve.curve_nodes_0_11_y`, `rgbcurve.curve_nodes_0_12_x`, `rgbcurve.curve_nodes_0_12_y`, `rgbcurve.curve_nodes_0_13_x`, `rgbcurve.curve_nodes_0_13_y`, `rgbcurve.curve_nodes_0_14_x`, `rgbcurve.curve_nodes_0_14_y`, `rgbcurve.curve_nodes_0_15_x`, `rgbcurve.curve_nodes_0_15_y`, `rgbcurve.curve_nodes_0_16_x`, `rgbcurve.curve_nodes_0_16_y`, `rgbcurve.curve_nodes_0_17_x`, `rgbcurve.curve_nodes_0_17_y`, `rgbcurve.curve_nodes_0_18_x`, `rgbcurve.curve_nodes_0_18_y`, `rgbcurve.curve_nodes_0_19_x`, `rgbcurve.curve_nodes_0_19_y`, `rgbcurve.curve_nodes_1_0_x`, `rgbcurve.curve_nodes_1_0_y`, `rgbcurve.curve_nodes_1_1_x`, `rgbcurve.curve_nodes_1_1_y`, `rgbcurve.curve_nodes_1_2_x`, `rgbcurve.curve_nodes_1_2_y`, `rgbcurve.curve_nodes_1_3_x`, `rgbcurve.curve_nodes_1_3_y`, `rgbcurve.curve_nodes_1_4_x`, `rgbcurve.curve_nodes_1_4_y`, `rgbcurve.curve_nodes_1_5_x`, `rgbcurve.curve_nodes_1_5_y`, `rgbcurve.curve_nodes_1_6_x`, `rgbcurve.curve_nodes_1_6_y`, `rgbcurve.curve_nodes_1_7_x`, `rgbcurve.curve_nodes_1_7_y`, `rgbcurve.curve_nodes_1_8_x`, `rgbcurve.curve_nodes_1_8_y`, `rgbcurve.curve_nodes_1_9_x`, `rgbcurve.curve_nodes_1_9_y`, `rgbcurve.curve_nodes_1_10_x`, `rgbcurve.curve_nodes_1_10_y`, `rgbcurve.curve_nodes_1_11_x`, `rgbcurve.curve_nodes_1_11_y`, `rgbcurve.curve_nodes_1_12_x`, `rgbcurve.curve_nodes_1_12_y`, `rgbcurve.curve_nodes_1_13_x`, `rgbcurve.curve_nodes_1_13_y`, `rgbcurve.curve_nodes_1_14_x`, `rgbcurve.curve_nodes_1_14_y`, `rgbcurve.curve_nodes_1_15_x`, `rgbcurve.curve_nodes_1_15_y`, `rgbcurve.curve_nodes_1_16_x`, `rgbcurve.curve_nodes_1_16_y`, `rgbcurve.curve_nodes_1_17_x`, `rgbcurve.curve_nodes_1_17_y`, `rgbcurve.curve_nodes_1_18_x`, `rgbcurve.curve_nodes_1_18_y`, `rgbcurve.curve_nodes_1_19_x`, `rgbcurve.curve_nodes_1_19_y`, `rgbcurve.curve_nodes_2_0_x`, `rgbcurve.curve_nodes_2_0_y`, `rgbcurve.curve_nodes_2_1_x`, `rgbcurve.curve_nodes_2_1_y`, `rgbcurve.curve_nodes_2_2_x`, `rgbcurve.curve_nodes_2_2_y`, `rgbcurve.curve_nodes_2_3_x`, `rgbcurve.curve_nodes_2_3_y`, `rgbcurve.curve_nodes_2_4_x`, `rgbcurve.curve_nodes_2_4_y`, `rgbcurve.curve_nodes_2_5_x`, `rgbcurve.curve_nodes_2_5_y`, `rgbcurve.curve_nodes_2_6_x`, `rgbcurve.curve_nodes_2_6_y`, `rgbcurve.curve_nodes_2_7_x`, `rgbcurve.curve_nodes_2_7_y`, `rgbcurve.curve_nodes_2_8_x`, `rgbcurve.curve_nodes_2_8_y`, `rgbcurve.curve_nodes_2_9_x`, `rgbcurve.curve_nodes_2_9_y`, `rgbcurve.curve_nodes_2_10_x`, `rgbcurve.curve_nodes_2_10_y`, `rgbcurve.curve_nodes_2_11_x`, `rgbcurve.curve_nodes_2_11_y`, `rgbcurve.curve_nodes_2_12_x`, `rgbcurve.curve_nodes_2_12_y`, `rgbcurve.curve_nodes_2_13_x`, `rgbcurve.curve_nodes_2_13_y`, `rgbcurve.curve_nodes_2_14_x`, `rgbcurve.curve_nodes_2_14_y`, `rgbcurve.curve_nodes_2_15_x`, `rgbcurve.curve_nodes_2_15_y`, `rgbcurve.curve_nodes_2_16_x`, `rgbcurve.curve_nodes_2_16_y`, `rgbcurve.curve_nodes_2_17_x`, `rgbcurve.curve_nodes_2_17_y`, `rgbcurve.curve_nodes_2_18_x`, `rgbcurve.curve_nodes_2_18_y`, `rgbcurve.curve_nodes_2_19_x`, `rgbcurve.curve_nodes_2_19_y`, `rgbcurve.curve_num_nodes_1`, `rgbcurve.curve_num_nodes_2`, `rgbcurve.curve_type_1`, `rgbcurve.curve_type_2`, `rgbcurve.curve_autoscale`, `rgbcurve.curve_nodes_0_0_x` of instance 1, `rgbcurve.curve_nodes_0_0_y` of instance 1, `rgbcurve.curve_nodes_0_3_x` of instance 1, `rgbcurve.curve_nodes_0_3_y` of instance 1, `rgbcurve.curve_nodes_0_4_x` of instance 1, `rgbcurve.curve_nodes_0_4_y` of instance 1, `rgbcurve.curve_nodes_0_5_x` of instance 1, `rgbcurve.curve_nodes_0_5_y` of instance 1, `rgbcurve.curve_nodes_0_6_x` of instance 1, `rgbcurve.curve_nodes_0_6_y` of instance 1, `rgbcurve.curve_nodes_0_7_x` of instance 1, `rgbcurve.curve_nodes_0_7_y` of instance 1, `rgbcurve.curve_nodes_0_8_x` of instance 1, `rgbcurve.curve_nodes_0_8_y` of instance 1, `rgbcurve.curve_nodes_0_9_x` of instance 1, `rgbcurve.curve_nodes_0_9_y` of instance 1, `rgbcurve.curve_nodes_0_10_x` of instance 1, `rgbcurve.curve_nodes_0_10_y` of instance 1, `rgbcurve.curve_nodes_0_11_x` of instance 1, `rgbcurve.curve_nodes_0_11_y` of instance 1, `rgbcurve.curve_nodes_0_12_x` of instance 1, `rgbcurve.curve_nodes_0_12_y` of instance 1, `rgbcurve.curve_nodes_0_13_x` of instance 1, `rgbcurve.curve_nodes_0_13_y` of instance 1, `rgbcurve.curve_nodes_0_14_x` of instance 1, `rgbcurve.curve_nodes_0_14_y` of instance 1, `rgbcurve.curve_nodes_0_15_x` of instance 1, `rgbcurve.curve_nodes_0_15_y` of instance 1, `rgbcurve.curve_nodes_0_16_x` of instance 1, `rgbcurve.curve_nodes_0_16_y` of instance 1, `rgbcurve.curve_nodes_0_17_x` of instance 1, `rgbcurve.curve_nodes_0_17_y` of instance 1, `rgbcurve.curve_nodes_0_18_x` of instance 1, `rgbcurve.curve_nodes_0_18_y` of instance 1, `rgbcurve.curve_nodes_0_19_x` of instance 1, `rgbcurve.curve_nodes_0_19_y` of instance 1, `rgbcurve.curve_nodes_1_0_x` of instance 1, `rgbcurve.curve_nodes_1_0_y` of instance 1, `rgbcurve.curve_nodes_1_1_x` of instance 1, `rgbcurve.curve_nodes_1_1_y` of instance 1, `rgbcurve.curve_nodes_1_2_x` of instance 1, `rgbcurve.curve_nodes_1_2_y` of instance 1, `rgbcurve.curve_nodes_1_3_x` of instance 1, `rgbcurve.curve_nodes_1_3_y` of instance 1, `rgbcurve.curve_nodes_1_4_x` of instance 1, `rgbcurve.curve_nodes_1_4_y` of instance 1, `rgbcurve.curve_nodes_1_5_x` of instance 1, `rgbcurve.curve_nodes_1_5_y` of instance 1, `rgbcurve.curve_nodes_1_6_x` of instance 1, `rgbcurve.curve_nodes_1_6_y` of instance 1, `rgbcurve.curve_nodes_1_7_x` of instance 1, `rgbcurve.curve_nodes_1_7_y` of instance 1, `rgbcurve.curve_nodes_1_8_x` of instance 1, `rgbcurve.curve_nodes_1_8_y` of instance 1, `rgbcurve.curve_nodes_1_9_x` of instance 1, `rgbcurve.curve_nodes_1_9_y` of instance 1, `rgbcurve.curve_nodes_1_10_x` of instance 1, `rgbcurve.curve_nodes_1_10_y` of instance 1, `rgbcurve.curve_nodes_1_11_x` of instance 1, `rgbcurve.curve_nodes_1_11_y` of instance 1, `rgbcurve.curve_nodes_1_12_x` of instance 1, `rgbcurve.curve_nodes_1_12_y` of instance 1, `rgbcurve.curve_nodes_1_13_x` of instance 1, `rgbcurve.curve_nodes_1_13_y` of instance 1, `rgbcurve.curve_nodes_1_14_x` of instance 1, `rgbcurve.curve_nodes_1_14_y` of instance 1, `rgbcurve.curve_nodes_1_15_x` of instance 1, `rgbcurve.curve_nodes_1_15_y` of instance 1, `rgbcurve.curve_nodes_1_16_x` of instance 1, `rgbcurve.curve_nodes_1_16_y` of instance 1, `rgbcurve.curve_nodes_1_17_x` of instance 1, `rgbcurve.curve_nodes_1_17_y` of instance 1, `rgbcurve.curve_nodes_1_18_x` of instance 1, `rgbcurve.curve_nodes_1_18_y` of instance 1, `rgbcurve.curve_nodes_1_19_x` of instance 1, `rgbcurve.curve_nodes_1_19_y` of instance 1, `rgbcurve.curve_nodes_2_0_x` of instance 1, `rgbcurve.curve_nodes_2_0_y` of instance 1, `rgbcurve.curve_nodes_2_1_x` of instance 1, `rgbcurve.curve_nodes_2_1_y` of instance 1, `rgbcurve.curve_nodes_2_2_x` of instance 1, `rgbcurve.curve_nodes_2_2_y` of instance 1, `rgbcurve.curve_nodes_2_3_x` of instance 1, `rgbcurve.curve_nodes_2_3_y` of instance 1, `rgbcurve.curve_nodes_2_4_x` of instance 1, `rgbcurve.curve_nodes_2_4_y` of instance 1, `rgbcurve.curve_nodes_2_5_x` of instance 1, `rgbcurve.curve_nodes_2_5_y` of instance 1, `rgbcurve.curve_nodes_2_6_x` of instance 1, `rgbcurve.curve_nodes_2_6_y` of instance 1, `rgbcurve.curve_nodes_2_7_x` of instance 1, `rgbcurve.curve_nodes_2_7_y` of instance 1, `rgbcurve.curve_nodes_2_8_x` of instance 1, `rgbcurve.curve_nodes_2_8_y` of instance 1, `rgbcurve.curve_nodes_2_9_x` of instance 1, `rgbcurve.curve_nodes_2_9_y` of instance 1, `rgbcurve.curve_nodes_2_10_x` of instance 1, `rgbcurve.curve_nodes_2_10_y` of instance 1, `rgbcurve.curve_nodes_2_11_x` of instance 1, `rgbcurve.curve_nodes_2_11_y` of instance 1, `rgbcurve.curve_nodes_2_12_x` of instance 1, `rgbcurve.curve_nodes_2_12_y` of instance 1, `rgbcurve.curve_nodes_2_13_x` of instance 1, `rgbcurve.curve_nodes_2_13_y` of instance 1, `rgbcurve.curve_nodes_2_14_x` of instance 1, `rgbcurve.curve_nodes_2_14_y` of instance 1, `rgbcurve.curve_nodes_2_15_x` of instance 1, `rgbcurve.curve_nodes_2_15_y` of instance 1, `rgbcurve.curve_nodes_2_16_x` of instance 1, `rgbcurve.curve_nodes_2_16_y` of instance 1, `rgbcurve.curve_nodes_2_17_x` of instance 1, `rgbcurve.curve_nodes_2_17_y` of instance 1, `rgbcurve.curve_nodes_2_18_x` of instance 1, `rgbcurve.curve_nodes_2_18_y` of instance 1, `rgbcurve.curve_nodes_2_19_x` of instance 1, `rgbcurve.curve_nodes_2_19_y` of instance 1, `rgbcurve.curve_num_nodes_1` of instance 1, `rgbcurve.curve_num_nodes_2` of instance 1, `rgbcurve.curve_type_1` of instance 1, `rgbcurve.curve_type_2` of instance 1, `rgbcurve.curve_autoscale` of instance 1, `rgbcurve.curve_nodes_0_0_x` of instance 2, `rgbcurve.curve_nodes_0_0_y` of instance 2, `rgbcurve.curve_nodes_0_3_x` of instance 2, `rgbcurve.curve_nodes_0_3_y` of instance 2, `rgbcurve.curve_nodes_0_4_x` of instance 2, `rgbcurve.curve_nodes_0_4_y` of instance 2, `rgbcurve.curve_nodes_0_5_x` of instance 2, `rgbcurve.curve_nodes_0_5_y` of instance 2, `rgbcurve.curve_nodes_0_6_x` of instance 2, `rgbcurve.curve_nodes_0_6_y` of instance 2, `rgbcurve.curve_nodes_0_7_x` of instance 2, `rgbcurve.curve_nodes_0_7_y` of instance 2, `rgbcurve.curve_nodes_0_8_x` of instance 2, `rgbcurve.curve_nodes_0_8_y` of instance 2, `rgbcurve.curve_nodes_0_9_x` of instance 2, `rgbcurve.curve_nodes_0_9_y` of instance 2, `rgbcurve.curve_nodes_0_10_x` of instance 2, `rgbcurve.curve_nodes_0_10_y` of instance 2, `rgbcurve.curve_nodes_0_11_x` of instance 2, `rgbcurve.curve_nodes_0_11_y` of instance 2, `rgbcurve.curve_nodes_0_12_x` of instance 2, `rgbcurve.curve_nodes_0_12_y` of instance 2, `rgbcurve.curve_nodes_0_13_x` of instance 2, `rgbcurve.curve_nodes_0_13_y` of instance 2, `rgbcurve.curve_nodes_0_14_x` of instance 2, `rgbcurve.curve_nodes_0_14_y` of instance 2, `rgbcurve.curve_nodes_0_15_x` of instance 2, `rgbcurve.curve_nodes_0_15_y` of instance 2, `rgbcurve.curve_nodes_0_16_x` of instance 2, `rgbcurve.curve_nodes_0_16_y` of instance 2, `rgbcurve.curve_nodes_0_17_x` of instance 2, `rgbcurve.curve_nodes_0_17_y` of instance 2, `rgbcurve.curve_nodes_0_18_x` of instance 2, `rgbcurve.curve_nodes_0_18_y` of instance 2, `rgbcurve.curve_nodes_0_19_x` of instance 2, `rgbcurve.curve_nodes_0_19_y` of instance 2, `rgbcurve.curve_nodes_1_0_x` of instance 2, `rgbcurve.curve_nodes_1_0_y` of instance 2, `rgbcurve.curve_nodes_1_3_x` of instance 2, `rgbcurve.curve_nodes_1_3_y` of instance 2, `rgbcurve.curve_nodes_1_4_x` of instance 2, `rgbcurve.curve_nodes_1_4_y` of instance 2, `rgbcurve.curve_nodes_1_5_x` of instance 2, `rgbcurve.curve_nodes_1_5_y` of instance 2, `rgbcurve.curve_nodes_1_6_x` of instance 2, `rgbcurve.curve_nodes_1_6_y` of instance 2, `rgbcurve.curve_nodes_1_7_x` of instance 2, `rgbcurve.curve_nodes_1_7_y` of instance 2, `rgbcurve.curve_nodes_1_8_x` of instance 2, `rgbcurve.curve_nodes_1_8_y` of instance 2, `rgbcurve.curve_nodes_1_9_x` of instance 2, `rgbcurve.curve_nodes_1_9_y` of instance 2, `rgbcurve.curve_nodes_1_10_x` of instance 2, `rgbcurve.curve_nodes_1_10_y` of instance 2, `rgbcurve.curve_nodes_1_11_x` of instance 2, `rgbcurve.curve_nodes_1_11_y` of instance 2, `rgbcurve.curve_nodes_1_12_x` of instance 2, `rgbcurve.curve_nodes_1_12_y` of instance 2, `rgbcurve.curve_nodes_1_13_x` of instance 2, `rgbcurve.curve_nodes_1_13_y` of instance 2, `rgbcurve.curve_nodes_1_14_x` of instance 2, `rgbcurve.curve_nodes_1_14_y` of instance 2, `rgbcurve.curve_nodes_1_15_x` of instance 2, `rgbcurve.curve_nodes_1_15_y` of instance 2, `rgbcurve.curve_nodes_1_16_x` of instance 2, `rgbcurve.curve_nodes_1_16_y` of instance 2, `rgbcurve.curve_nodes_1_17_x` of instance 2, `rgbcurve.curve_nodes_1_17_y` of instance 2, `rgbcurve.curve_nodes_1_18_x` of instance 2, `rgbcurve.curve_nodes_1_18_y` of instance 2, `rgbcurve.curve_nodes_1_19_x` of instance 2, `rgbcurve.curve_nodes_1_19_y` of instance 2, `rgbcurve.curve_nodes_2_0_x` of instance 2, `rgbcurve.curve_nodes_2_0_y` of instance 2, `rgbcurve.curve_nodes_2_3_x` of instance 2, `rgbcurve.curve_nodes_2_3_y` of instance 2, `rgbcurve.curve_nodes_2_4_x` of instance 2, `rgbcurve.curve_nodes_2_4_y` of instance 2, `rgbcurve.curve_nodes_2_5_x` of instance 2, `rgbcurve.curve_nodes_2_5_y` of instance 2, `rgbcurve.curve_nodes_2_6_x` of instance 2, `rgbcurve.curve_nodes_2_6_y` of instance 2, `rgbcurve.curve_nodes_2_7_x` of instance 2, `rgbcurve.curve_nodes_2_7_y` of instance 2, `rgbcurve.curve_nodes_2_8_x` of instance 2, `rgbcurve.curve_nodes_2_8_y` of instance 2, `rgbcurve.curve_nodes_2_9_x` of instance 2, `rgbcurve.curve_nodes_2_9_y` of instance 2, `rgbcurve.curve_nodes_2_10_x` of instance 2, `rgbcurve.curve_nodes_2_10_y` of instance 2, `rgbcurve.curve_nodes_2_11_x` of instance 2, `rgbcurve.curve_nodes_2_11_y` of instance 2, `rgbcurve.curve_nodes_2_12_x` of instance 2, `rgbcurve.curve_nodes_2_12_y` of instance 2, `rgbcurve.curve_nodes_2_13_x` of instance 2, `rgbcurve.curve_nodes_2_13_y` of instance 2, `rgbcurve.curve_nodes_2_14_x` of instance 2, `rgbcurve.curve_nodes_2_14_y` of instance 2, `rgbcurve.curve_nodes_2_15_x` of instance 2, `rgbcurve.curve_nodes_2_15_y` of instance 2, `rgbcurve.curve_nodes_2_16_x` of instance 2, `rgbcurve.curve_nodes_2_16_y` of instance 2, `rgbcurve.curve_nodes_2_17_x` of instance 2, `rgbcurve.curve_nodes_2_17_y` of instance 2, `rgbcurve.curve_nodes_2_18_x` of instance 2, `rgbcurve.curve_nodes_2_18_y` of instance 2, `rgbcurve.curve_nodes_2_19_x` of instance 2, `rgbcurve.curve_nodes_2_19_y` of instance 2, `rgbcurve.preserve_colors` of instance 2.

### Levels (`levels`) — darktable's rgblevels

Operations: `rgblevels`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Black (`luma_black`) | `rgblevels.levels_0_black` | same value |
| Grey (`luma_grey`) | `rgblevels.levels_0_grey` | same value |
| White (`luma_white`) | `rgblevels.levels_0_white` | same value |
| Black (`red_black`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.5 → `independent_channels`; 0.8 → `independent_channels` |
| Black (`red_black`) | `rgblevels.levels_0_black` of instance 1 | same value |
| Grey (`red_grey`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.8 → `independent_channels` |
| Grey (`red_grey`) | `rgblevels.levels_0_grey` of instance 1 | same value |
| White (`red_white`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.5 → `independent_channels`; 0.8 → `independent_channels` |
| White (`red_white`) | `rgblevels.levels_0_white` of instance 1 | same value |
| Black (`green_black`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.5 → `independent_channels`; 0.8 → `independent_channels` |
| Black (`green_black`) | `rgblevels.levels_1_black` of instance 1 | same value |
| Grey (`green_grey`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.8 → `independent_channels` |
| Grey (`green_grey`) | `rgblevels.levels_1_grey` of instance 1 | same value |
| White (`green_white`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.5 → `independent_channels`; 0.8 → `independent_channels` |
| White (`green_white`) | `rgblevels.levels_1_white` of instance 1 | same value |
| Black (`blue_black`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.5 → `independent_channels`; 0.8 → `independent_channels` |
| Black (`blue_black`) | `rgblevels.levels_2_black` of instance 1 | same value |
| Grey (`blue_grey`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.8 → `independent_channels` |
| Grey (`blue_grey`) | `rgblevels.levels_2_grey` of instance 1 | same value |
| White (`blue_white`) | `rgblevels.autoscale` of instance 1 | 0.2 → `independent_channels`; 0.5 → `independent_channels`; 0.8 → `independent_channels` |
| White (`blue_white`) | `rgblevels.levels_2_white` of instance 1 | same value |
| Preserve colours (`preserve_colours`) | `rgblevels.preserve_colors` | one of: |
| ↳ None (`none`) | | `none` |
| ↳ Luminance (`luminance`) | | `luminance` |
| ↳ Max RGB (`max_rgb`) | | `max_rgb` |
| ↳ Average RGB (`average_rgb`) | | `average_rgb` |
| ↳ Sum RGB (`sum_rgb`) | | `sum_rgb` |
| ↳ Norm RGB (`norm_rgb`) | | `norm_rgb` |
| ↳ Basic power (`basic_power`) | | `basic_power` |

Moving no operation parameter when set alone: Works on (`works_on`).

Owned, moved by no control probed alone: `rgblevels.autoscale`, `rgblevels.levels_1_black`, `rgblevels.levels_1_grey`, `rgblevels.levels_1_white`, `rgblevels.levels_2_black`, `rgblevels.levels_2_grey`, `rgblevels.levels_2_white`, `rgblevels.preserve_colors` of instance 1.

### Haze Removal (`haze_removal`) — darktable's hazeremoval

Operations: `hazeremoval`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Strength (`strength`) | `hazeremoval.strength` | same value |
| Distance (`distance`) | `hazeremoval.distance` | same value |

### Primaries (`primaries`) — darktable's primaries

Operations: `primaries`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Red hue (`red_hue`) | `primaries.red_hue` | -110 → -1.919862; 110 → 1.919862 |
| Red purity (`red_purity`) | `primaries.red_purity` | 0.8 → 1.008; 150 → 2.5; 300 → 4 |
| Green hue (`green_hue`) | `primaries.green_hue` | -110 → -1.919862; 110 → 1.919862 |
| Green purity (`green_purity`) | `primaries.green_purity` | 0.8 → 1.008; 150 → 2.5; 300 → 4 |
| Blue hue (`blue_hue`) | `primaries.blue_hue` | -110 → -1.919862; 110 → 1.919862 |
| Blue purity (`blue_purity`) | `primaries.blue_purity` | 0.8 → 1.008; 150 → 2.5; 300 → 4 |
| Tint hue (`tint_hue`) | `primaries.achromatic_tint_hue` | -110 → -1.919862; 110 → 1.919862 |
| Tint purity (`tint_purity`) | `primaries.achromatic_tint_purity` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |

### Grain (`grain`) — darktable's grain

Operations: `grain`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Coarseness (`coarseness`) | `grain.scale` | 1300 → 6.097561; 3200 → 15.009381; 5100 → 23.921202 |
| Strength (`strength`) | `grain.strength` | same value |
| Mid-tones bias (`mid_tones_bias`) | `grain.midtones_bias` | same value |

### Soften (`soften`) — darktable's soften

Operations: `soften`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Size (`size`) | `soften.size` | same value |
| Saturation (`saturation`) | `soften.saturation` | same value |
| Brightness (`brightness`) | `soften.brightness` | same value |
| Mix (`mix`) | `soften.amount` | same value |

### Vignetting (`vignetting`) — darktable's vignette

Operations: `vignette`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Size (`size`) | `vignette.scale` | same value |
| Feather (`feather`) | `vignette.falloff_scale` | same value |
| Brightness (`brightness`) | `vignette.brightness` | same value |
| Saturation (`saturation`) | `vignette.saturation` | same value |
| Horizontal centre (`horizontal_centre`) | `vignette.center_x` | same value |
| Vertical centre (`vertical_centre`) | `vignette.center_y` | same value |
| Shape (`shape`) | `vignette.shape` | same value |
| Automatic ratio (`automatic_ratio`) | `vignette.autoratio` | same value |
| Width/height ratio (`width_height_ratio`) | `vignette.whratio` | same value |

Only their default ported: Dithering (`dithering`).

Owned, moved by no control probed alone: `vignette.dithering`, `vignette.unbound`.

### Crop (`crop`) — darktable's crop

Operations: `crop`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Left (`left`) | `crop.cx` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Right (`right`) | `crop.cw` | 20 → 0.8; 50 → 0.5; 79 → 0.21 |
| Top (`top`) | `crop.cy` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Bottom (`bottom`) | `crop.ch` | 20 → 0.8; 50 → 0.5; 79 → 0.21 |
| Aspect's first term (`aspect_first_term`) | `crop.ratio_d` | same value |
| Aspect's second term (`aspect_second_term`) | `crop.ratio_n` | same value |

### Tones (`tones`) — no darktable module

Operations: `tones`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Highlights (`highlights`) | `tones.highlights` | same value |
| Shadows (`shadows`) | `tones.shadows` | same value |
| Whites (`whites`) | `tones.whites` | same value |
| Blacks (`blacks`) | `tones.blacks` | same value |
