# How the tools' controls map to darktable's parameters

Each processing tool's controls against darktable's module parameters, for the import of darktable's edits (decision 51). A tool and its controls are named by their English labels and ids (decision 136); the operation parameters stay darktable's, written `operation.parameter`.

## How to read this

- A row is one control and the darktable parameter it sets. "Same value" means the parameter holds what the control shows; otherwise the row gives a few probed pairs, `ours → darktable's`, which show a transfer such as AgX's pivot in EV.
- A choice has a row for each option, with the value its parameter takes: darktable's enum name where the operation's schema has one, its number otherwise.
- Under each table: the controls that move no operation parameter when set alone, the controls with only their default ported, and the parameters the tool holds with no control.

This file is generated from the real bindings by `crates/tools/tests/darktable_mapping.rs`: each control is set alone, off its default, on a colour raw, and the parameters `bind` then sets are read back, so a control that only moves a parameter together with another is not seen. A change to a tool's page shows as a change here. When a binding changes on purpose, regenerate it and review the diff:

```sh
APERTRUST_BLESS=1 cargo test -p apertrust-tools --test darktable_mapping
```

## Tools

- [Raw black/white point (`rawprepare`) — darktable's rawprepare](#raw-blackwhite-point-rawprepare--darktables-rawprepare)
- [Highlight reconstruction (`highlights`) — darktable's highlights](#highlight-reconstruction-highlights--darktables-highlights)
- [Demosaic (`demosaic`) — darktable's demosaic](#demosaic-demosaic--darktables-demosaic)
- [Input colour profile (`colorin`) — darktable's colorin](#input-colour-profile-colorin--darktables-colorin)
- [AgX (`agx`) — darktable's agx](#agx-agx--darktables-agx)
- [Output colour profile (`colorout`) — darktable's colorout](#output-colour-profile-colorout--darktables-colorout)
- [White balance (`white_balance`) — darktable's temperature](#white-balance-white_balance--darktables-temperature)
- [Rotate and perspective (`ashift`) — darktable's ashift](#rotate-and-perspective-ashift--darktables-ashift)
- [Orientation (`flip`) — darktable's flip](#orientation-flip--darktables-flip)
- [Exposure (`exposure`) — darktable's exposure](#exposure-exposure--darktables-exposure)
- [Colour calibration (`colour_calibration`) — darktable's channelmixerrgb](#colour-calibration-colour_calibration--darktables-channelmixerrgb)
- [Tone equalizer (`toneequal`) — darktable's toneequal](#tone-equalizer-toneequal--darktables-toneequal)
- [Colour balance RGB (`colorbalancergb`) — darktable's colorbalancergb](#colour-balance-rgb-colorbalancergb--darktables-colorbalancergb)
- [Colour equalizer (`colorequal`) — darktable's colorequal](#colour-equalizer-colorequal--darktables-colorequal)
- [Tone curve (`tone_curve`) — darktable's rgbcurve](#tone-curve-tone_curve--darktables-rgbcurve)
- [Haze removal (`hazeremoval`) — darktable's hazeremoval](#haze-removal-hazeremoval--darktables-hazeremoval)
- [RGB primaries (`primaries`) — darktable's primaries](#rgb-primaries-primaries--darktables-primaries)
- [Grain (`grain`) — darktable's grain](#grain-grain--darktables-grain)
- [Soften (`soften`) — darktable's soften](#soften-soften--darktables-soften)
- [Vignetting (`vignette`) — darktable's vignette](#vignetting-vignette--darktables-vignette)
- [Crop (`crop`) — darktable's crop](#crop-crop--darktables-crop)
- [Tones (`tones`) — no darktable module](#tones-tones--no-darktable-module)

### Raw black/white point (`rawprepare`) — darktable's rawprepare

Operations: `rawprepare`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Black level 0 (`raw_black_level_separate_0`) | `rawprepare.raw_black_level_separate_0` | same value |
| Black level 1 (`raw_black_level_separate_1`) | `rawprepare.raw_black_level_separate_1` | same value |
| Black level 2 (`raw_black_level_separate_2`) | `rawprepare.raw_black_level_separate_2` | same value |
| Black level 3 (`raw_black_level_separate_3`) | `rawprepare.raw_black_level_separate_3` | same value |
| White point (`raw_white_point`) | `rawprepare.raw_white_point` | same value |

Only their default ported: Flat field correction (`flat_field`).

Fixed: `rawprepare.left`, `rawprepare.top`, `rawprepare.right`, `rawprepare.bottom`.

Owned, moved by no control probed alone: `rawprepare.flat_field`.

### Highlight reconstruction (`highlights`) — darktable's highlights

Operations: `highlights`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Clipping threshold (`clip`) | `highlights.clip` | same value |

Only their default ported: Method (`mode`), Combine (`combine`), Candidating (`candidating`), Rebuild (`recovery`), Strength (`strength`), Noise level (`noise_level`), Iterations (`iterations`), Inpaint a flat colour (`solid_color`), Diameter of reconstruction (`scales`).

Owned, moved by no control probed alone: `highlights.mode`.

### Demosaic (`demosaic`) — darktable's demosaic

Operations: `demosaic`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Method (`demosaicing_method`) | `demosaic.demosaicing_method` | one of: |
| ↳ PPG (`ppg`) | | not ported |
| ↳ AMaZE (`amaze`) | | not ported |
| ↳ VNG4 (`vng4`) | | not ported |
| ↳ RCD (`rcd`) | | `rcd` |
| ↳ LMMSE (`lmmse`) | | not ported |
| ↳ RCD (dual) (`rcd_dual`) | | not ported |
| ↳ AMaZE (dual) (`amaze_dual`) | | not ported |
| ↳ Passthrough (monochrome) (`passthrough_monochrome`) | | not ported |
| ↳ Photosite colour (debug) (`photosite_color`) | | not ported |
| ↳ VNG (`vng`) | | not ported |
| ↳ Markesteijn 1-pass (`markesteijn`) | | `markesteijn` |
| ↳ Markesteijn 3-pass (`markesteijn_3`) | | not ported |
| ↳ Frequency domain chroma (`fdc`) | | not ported |
| ↳ Markesteijn 3-pass (dual) (`markesteijn_3_dual`) | | not ported |
| ↳ Passthrough (monochrome) (`passthrough_monochrome_xtrans`) | | not ported |
| ↳ Photosite colour (debug) (`photosite_color_xtrans`) | | not ported |
| ↳ Monochrome (`monochrome`) | | not ported |

Only their default ported: Dual threshold (`dual_thrs`), Edge threshold (`median_thrs`), LMMSE refine (`lmmse_refine`), Colour smoothing (`color_smoothing`), Match greens (`green_eq`), Capture sharpen (`cs_enabled`), Iterations (`cs_iter`), Radius (`cs_radius`), Contrast sensitivity (`cs_thrs`), Corner boost (`cs_boost`), Sharp centre (`cs_center`).

Owned, moved by no control probed alone: `demosaic.green_eq`, `demosaic.median_thrs`, `demosaic.color_smoothing`, `demosaic.lmmse_refine`, `demosaic.dual_thrs`, `demosaic.cs_radius`, `demosaic.cs_thrs`, `demosaic.cs_boost`, `demosaic.cs_iter`, `demosaic.cs_center`, `demosaic.cs_enabled`.

### Input colour profile (`colorin`) — darktable's colorin

Operations: `colorin`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Input profile (`type`) | `colorin.type` | one of: |
| ↳ Embedded matrix (`embedded_matrix`) | | `embedded_matrix` |
| ↳ Standard colour matrix (`standard_matrix`) | | `standard_matrix` |
| ↳ sRGB (`srgb`) | | not ported |
| ↳ Adobe RGB (compatible) (`adobe_rgb`) | | not ported |
| ↳ Linear Rec709 RGB (`lin_rec709`) | | `lin_rec709` |
| ↳ Rec709 RGB (`rec709`) | | not ported |
| ↳ Linear Rec2020 RGB (`lin_rec2020`) | | `lin_rec2020` |
| ↳ PQ Rec2020 RGB (`pq_rec2020`) | | not ported |
| ↳ HLG Rec2020 RGB (`hlg_rec2020`) | | not ported |
| ↳ PQ P3 RGB (`pq_p3`) | | not ported |
| ↳ HLG P3 RGB (`hlg_p3`) | | not ported |
| ↳ Display P3 RGB (`display_p3`) | | not ported |
| ↳ Linear ProPhoto RGB (`prophoto_rgb`) | | not ported |
| ↳ Linear XYZ (`xyz`) | | not ported |
| ↳ Lab (`lab`) | | not ported |
| ↳ Linear infrared BGR (`infrared`) | | not ported |
| ↳ BRG (for testing) (`brg`) | | not ported |
| Gamut clipping (`normalize`) | `colorin.normalize` | one of: |
| ↳ Off (`off`) | | `off` |
| ↳ sRGB (`srgb`) | | `srgb` |
| ↳ Adobe RGB (compatible) (`adobe_rgb`) | | `adobe_rgb` |
| ↳ Linear Rec709 RGB (`lin_rec709`) | | `lin_rec709` |
| ↳ Linear Rec2020 RGB (`lin_rec2020`) | | `lin_rec2020` |

Only their default ported: Working profile (`type_work`).

Fixed: `colorin.intent`, `colorin.blue_mapping`.

Owned, moved by no control probed alone: `colorin.type_work`.

### AgX (`agx`) — darktable's agx

Operations: `agx`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| White relative exposure (`range_white_relative_ev`) | `agx.curve_pivot_x` | 4.1 → 0.70922; 10 → 0.5; 16 → 0.384615 |
| White relative exposure (`range_white_relative_ev`) | `agx.range_white_relative_ev` | same value |
| Black relative exposure (`range_black_relative_ev`) | `agx.curve_pivot_x` | -16 → 0.711111; -4.1 → 0.386792 |
| Black relative exposure (`range_black_relative_ev`) | `agx.range_black_relative_ev` | same value |
| Pivot relative exposure (`curve_pivot_x`) | `agx.curve_pivot_x` | -12 → 0; 12 → 1 |
| Pivot target output (`curve_pivot_y_linear_output`) | `agx.curve_pivot_y_linear_output` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Contrast (`curve_contrast_around_pivot`) | `agx.curve_contrast_around_pivot` | same value |
| Shoulder power (`curve_shoulder_power`) | `agx.curve_shoulder_power` | same value |
| Toe power (`curve_toe_power`) | `agx.curve_toe_power` | same value |
| Shoulder start (`curve_linear_ratio_above_pivot`) | `agx.curve_linear_ratio_above_pivot` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Target white (`curve_target_display_white_ratio`) | `agx.curve_target_display_white_ratio` | 36 → 0.36; 60 → 0.6; 84 → 0.84 |
| Toe start (`curve_linear_ratio_below_pivot`) | `agx.curve_linear_ratio_below_pivot` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Target black (`curve_target_display_black_ratio`) | `agx.curve_target_display_black_ratio` | 3 → 0.03; 7.5 → 0.075; 12 → 0.12 |
| Keep the pivot on the diagonal (`auto_gamma`) | `agx.auto_gamma` | same value |
| Curve y gamma (`curve_gamma`) | `agx.curve_gamma` | same value |
| Slope (`look_slope`) | `agx.look_slope` | same value |
| Lift (`look_lift`) | `agx.look_lift` | same value |
| Brightness (`look_brightness`) | `agx.look_brightness` | same value |
| Saturation (`look_saturation`) | `agx.look_saturation` | 200 → 2; 500 → 5; 800 → 8 |
| Preserve hue (`look_original_hue_mix_ratio`) | `agx.look_original_hue_mix_ratio` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Base primaries (`base_primaries`) | `agx.base_primaries` | one of: |
| ↳ Export profile (`export_profile`) | | not ported |
| ↳ Working profile (`working_profile`) | | `working_profile` |
| ↳ Rec2020 (`rec2020`) | | `rec2020` |
| ↳ Display P3 (`display_p3`) | | `display_p3` |
| ↳ Adobe RGB (compatible) (`adobe_rgb`) | | `adobe_rgb` |
| ↳ sRGB (`srgb`) | | `srgb` |
| Disable adjustments (`disable_primaries_adjustments`) | `agx.disable_primaries_adjustments` | same value |
| Red attenuation (`red_inset`) | `agx.red_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Red rotation (`red_rotation`) | `agx.red_rotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Green attenuation (`green_inset`) | `agx.green_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Green rotation (`green_rotation`) | `agx.green_rotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Blue attenuation (`blue_inset`) | `agx.blue_inset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Blue rotation (`blue_rotation`) | `agx.blue_rotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Reverse all (`completely_reverse_primaries`) | `agx.completely_reverse_primaries` | same value |
| Master purity boost (`master_outset_ratio`) | `agx.master_outset_ratio` | 40 → 0.4; 160 → 1.6 |
| Master rotation reversal (`master_unrotation_ratio`) | `agx.master_unrotation_ratio` | 40 → 0.4; 100 → 1; 160 → 1.6 |
| Red purity boost (`red_outset`) | `agx.red_outset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Red reverse rotation (`red_unrotation`) | `agx.red_unrotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Green purity boost (`green_outset`) | `agx.green_outset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Green reverse rotation (`green_unrotation`) | `agx.green_unrotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |
| Blue purity boost (`blue_outset`) | `agx.blue_outset` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Blue reverse rotation (`blue_unrotation`) | `agx.blue_unrotation` | -18 → -0.314159; 0 → 0; 18 → 0.314159 |

Moving no operation parameter when set alone: Dynamic range scaling (`dynamic_range_scaling`).

### Output colour profile (`colorout`) — darktable's colorout

Operations: `colorout`.

| Control | darktable parameter | Value |
| --- | --- | --- |

Only their default ported: Export profile (`type`).

Fixed: `colorout.intent`.

Owned, moved by no control probed alone: `colorout.type`.

### White balance (`white_balance`) — darktable's temperature

Operations: `temperature`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Red (`red`) | `temperature.red` | same value |
| Green (`green`) | `temperature.green` | same value |
| Blue (`blue`) | `temperature.blue` | same value |
| Settings (`light`) | `temperature.preset` | one of: |
| ↳ As shot (`as_shot`) | | `as_shot` |
| ↳ From image area (`picked_area`) | | `spot` |
| ↳ User modified (`custom`) | | `user` |
| ↳ Camera reference (`calibration_reference`) | | `d65` |
| ↳ Unknown (`unknown`) | | not ported |
| ↳ As shot to reference (`d65_late`) | | not ported |
| ↳ Daylight (`daylight`) … 8500 K (`kelvin_8500`) (90 options) | | `camera` |
| Prepare for Colour calibration (`prepare_for_colour_calibration`) | `temperature.late_correction` | same value |

Views, stored as the controls above: Temperature, Tint (over `red`, `green`, `blue`).

Only their default ported: Emerald (`emerald`).

Owned, moved by no control probed alone: `temperature.various`.

### Rotate and perspective (`ashift`) — darktable's ashift

Operations: `ashift`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Rotation (`rotation`) | `ashift.rotation` | -110 → 110; 110 → -110 |
| Lens shift (vertical) (`lensshift_v`) | `ashift.lensshift_v` | same value |
| Lens shift (horizontal) (`lensshift_h`) | `ashift.lensshift_h` | same value |
| Shear (`shear`) | `ashift.shear` | same value |
| Lens model (`mode`) | `ashift.mode` | one of: |
| ↳ Generic (`generic`) | | `generic` |
| ↳ Specific (`specific`) | | `specific` |
| Focal length (`f_length`) | `ashift.f_length` | same value |
| Crop factor (`crop_factor`) | `ashift.crop_factor` | same value |
| Aspect adjust (`aspect`) | `ashift.aspect` | same value |
| Left edge (`cl`) | `ashift.cl` | same value |
| Right edge (`cr`) | `ashift.cr` | same value |
| Top edge (`ct`) | `ashift.ct` | same value |
| Bottom edge (`cb`) | `ashift.cb` | same value |

Moving no operation parameter when set alone: Automatic cropping (`cropmode`).

Fixed: `ashift.orthocorr`.

### Orientation (`flip`) — darktable's flip

Operations: `flip`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Transform (`orientation`) | `flip.orientation` | one of: |
| ↳ Autodetect (`auto`) | | `auto` |
| ↳ No rotation (`none`) | | `none` |
| ↳ Flip vertically (`flip_vertically`) | | `flip_vertically` |
| ↳ Flip horizontally (`flip_horizontally`) | | `flip_horizontally` |
| ↳ Rotate 180° (`rotate_180`) | | `rotate_180` |
| ↳ Transpose (`transpose`) | | `transpose` |
| ↳ Rotate −90° (`rotate_cw_90`) | | `rotate_cw_90` |
| ↳ Rotate 90° (`rotate_ccw_90`) | | `rotate_ccw_90` |
| ↳ Transverse (`transverse`) | | `transverse` |

### Exposure (`exposure`) — darktable's exposure

Operations: `exposure`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Mode (`mode`) | `exposure.mode` | one of: |
| ↳ Manual (`manual`) | | `manual` |
| ↳ Automatic (`automatic`) | | `automatic` |
| Undo exposure compensation (`camera_bias`) | `exposure.compensate_exposure_bias` | same value |
| Undo highlight protection (`compensate_hilite_pres`) | `exposure.compensate_hilite_pres` | same value |
| Exposure (`exposure`) | `exposure.exposure` | same value |
| Meter at (`deflicker_percentile`) | `exposure.deflicker_percentile` | same value |
| Place at (`deflicker_target_level`) | `exposure.deflicker_target_level` | same value |
| Black level correction (`black_level`) | `exposure.black` | -0.6 → -0.600244; 0.6 → 0.599756 |

### Colour calibration (`colour_calibration`) — darktable's channelmixerrgb

Operations: `channelmixerrgb`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Adaptation (`method`) | `channelmixerrgb.adaptation` | one of: |
| ↳ Linear Bradford (ICC v4) (`classic`) | | `linear_bradford` |
| ↳ CAT16 (CIECAM16) (`best`) | | `cat16` |
| ↳ Non-linear Bradford (`original`) | | `full_bradford` |
| ↳ XYZ (`simple`) | | `xyz` |
| ↳ None (bypass) (`none`) | | `rgb` |
| Illuminant (`light`) | `channelmixerrgb.illuminant` | one of: |
| ↳ Same as pipeline (D50) (`no_correction`) | | `pipe` |
| ↳ A (incandescent) (`tungsten`) | | `a` |
| ↳ D (daylight) (`daylight`) | | `d` |
| ↳ E (equi-energy) (`equal_energy`) | | `e` |
| ↳ F (fluorescent) (`fluorescent`) | | `f` |
| ↳ LED (LED light) (`led`) | | `led` |
| ↳ Planckian (black body) (`black_body`) | | `bb` |
| ↳ Custom (`custom`) | | `custom` |
| ↳ As shot in camera (`as_shot`) | | `camera` |
| ↳ From White balance (`from_white_balance`) | | `from_wb` |
| F source (`fluorescent_type`) | `channelmixerrgb.illum_fluo` | one of: |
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
| LED source (`led_type`) | `channelmixerrgb.illum_led` | one of: |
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
| Clip negative RGB from gamut (`clip_out_of_range_colours`) | `channelmixerrgb.clip` | same value |
| Input R (`red_from_red`) | `channelmixerrgb.red_0` | same value |
| Input G (`red_from_green`) | `channelmixerrgb.red_1` | same value |
| Input B (`red_from_blue`) | `channelmixerrgb.red_2` | same value |
| Normalise channels (`red_balanced`) | `channelmixerrgb.normalize_R` | same value |
| Input R (`green_from_red`) | `channelmixerrgb.green_0` | same value |
| Input G (`green_from_green`) | `channelmixerrgb.green_1` | same value |
| Input B (`green_from_blue`) | `channelmixerrgb.green_2` | same value |
| Normalise channels (`green_balanced`) | `channelmixerrgb.normalize_G` | same value |
| Input R (`blue_from_red`) | `channelmixerrgb.blue_0` | same value |
| Input G (`blue_from_green`) | `channelmixerrgb.blue_1` | same value |
| Input B (`blue_from_blue`) | `channelmixerrgb.blue_2` | same value |
| Normalise channels (`blue_balanced`) | `channelmixerrgb.normalize_B` | same value |
| Input R (`colourfulness_red`) | `channelmixerrgb.saturation_0` | same value |
| Input G (`colourfulness_green`) | `channelmixerrgb.saturation_1` | same value |
| Input B (`colourfulness_blue`) | `channelmixerrgb.saturation_2` | same value |
| Normalise channels (`colourfulness_balanced`) | `channelmixerrgb.normalize_sat` | same value |
| Input R (`brightness_red`) | `channelmixerrgb.lightness_0` | same value |
| Input G (`brightness_green`) | `channelmixerrgb.lightness_1` | same value |
| Input B (`brightness_blue`) | `channelmixerrgb.lightness_2` | same value |
| Normalise channels (`brightness_balanced`) | `channelmixerrgb.normalize_light` | same value |
| Input R (`black_and_white_red`) | `channelmixerrgb.grey_0` | same value |
| Input G (`black_and_white_green`) | `channelmixerrgb.grey_1` | same value |
| Input B (`black_and_white_blue`) | `channelmixerrgb.grey_2` | same value |
| Normalise channels (`black_and_white_balanced`) | `channelmixerrgb.normalize_grey` | same value |

Views, stored as the controls above: Hue, Chroma (over `x`, `y`).

Fixed: `channelmixerrgb.version`, `channelmixerrgb.checker_box_set`, `channelmixerrgb.checker_box_0`, `channelmixerrgb.checker_box_1`, `channelmixerrgb.checker_box_2`, `channelmixerrgb.checker_box_3`, `channelmixerrgb.checker_box_4`, `channelmixerrgb.checker_box_5`, `channelmixerrgb.checker_box_6`, `channelmixerrgb.checker_box_7`.

### Tone equalizer (`toneequal`) — darktable's toneequal

Operations: `toneequal`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| −8 EV (`noise`) | `toneequal.noise` | same value |
| −7 EV (`ultra_deep_blacks`) | `toneequal.ultra_deep_blacks` | same value |
| −6 EV (`deep_blacks`) | `toneequal.deep_blacks` | same value |
| −5 EV (`blacks`) | `toneequal.blacks` | same value |
| −4 EV (`shadows`) | `toneequal.shadows` | same value |
| −3 EV (`midtones`) | `toneequal.midtones` | same value |
| −2 EV (`highlights`) | `toneequal.highlights` | same value |
| −1 EV (`whites`) | `toneequal.whites` | same value |
| +0 EV (`speculars`) | `toneequal.speculars` | same value |
| Curve smoothing (`smoothing`) | `toneequal.smoothing` | -1.5 → 0.840896; -0.33 → 1.261377; 0.87 → 1.911891 |
| Mask exposure compensation (`exposure_boost`) | `toneequal.exposure_boost` | same value |
| Mask contrast compensation (`contrast_boost`) | `toneequal.contrast_boost` | same value |
| Luminance estimator (`method`) | `toneequal.method` | one of: |
| ↳ RGB average (`rgb_average`) | | `rgb_average` |
| ↳ HSL lightness (`hsl_lightness`) | | `hsl_lightness` |
| ↳ HSV value / RGB max (`hsv_value`) | | `hsv_value` |
| ↳ RGB sum (`rgb_sum`) | | `rgb_sum` |
| ↳ RGB euclidean norm (`rgb_euclidean_norm`) | | `rgb_euclidean_norm` |
| ↳ RGB power norm (`rgb_power_norm`) | | `rgb_power_norm` |
| ↳ RGB geometric mean (`rgb_geometric_mean`) | | `rgb_geometric_mean` |
| Preserve details (`details`) | `toneequal.details` | one of: |
| ↳ No (`none`) | | `none` |
| ↳ Averaged guided filter (`averaged_guided_filter`) | | not ported |
| ↳ Guided filter (`guided_filter`) | | not ported |
| ↳ Averaged EIGF (`averaged_eigf`) | | `averaged_eigf` |
| ↳ EIGF (`eigf`) | | `eigf` |
| Filter diffusion (`iterations`) | `toneequal.iterations` | 4.8 → 5; 11 → 11; 16 → 16 |
| Smoothing diameter (`blending`) | `toneequal.blending` | same value |
| Edges refinement/feathering (`feathering`) | `toneequal.feathering` | same value |
| Mask quantisation (`quantization`) | `toneequal.quantization` | same value |

### Colour balance RGB (`colorbalancergb`) — darktable's colorbalancergb

Operations: `colorbalancergb`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Hue shift (`hue_angle`) | `colorbalancergb.hue_angle` | same value |
| Global vibrance (`vibrance`) | `colorbalancergb.vibrance` | -60 → -0.6; 60 → 0.6 |
| Contrast (`contrast`) | `colorbalancergb.contrast` | -60 → -0.6; 60 → 0.6 |
| Global chroma (`chroma_global`) | `colorbalancergb.chroma_global` | -60 → -0.6; 60 → 0.6 |
| Shadows (`chroma_shadows`) | `colorbalancergb.chroma_shadows` | -60 → -0.6; 60 → 0.6 |
| Mid-tones (`chroma_midtones`) | `colorbalancergb.chroma_midtones` | -60 → -0.6; 60 → 0.6 |
| Highlights (`chroma_highlights`) | `colorbalancergb.chroma_highlights` | -60 → -0.6; 60 → 0.6 |
| Global saturation (`saturation_global`) | `colorbalancergb.saturation_global` | -60 → -0.6; 60 → 0.6 |
| Shadows (`saturation_shadows`) | `colorbalancergb.saturation_shadows` | -60 → -0.6; 60 → 0.6 |
| Mid-tones (`saturation_midtones`) | `colorbalancergb.saturation_midtones` | -60 → -0.6; 60 → 0.6 |
| Highlights (`saturation_highlights`) | `colorbalancergb.saturation_highlights` | -60 → -0.6; 60 → 0.6 |
| Global brilliance (`brilliance_global`) | `colorbalancergb.brilliance_global` | -60 → -0.6; 60 → 0.6 |
| Shadows (`brilliance_shadows`) | `colorbalancergb.brilliance_shadows` | -60 → -0.6; 60 → 0.6 |
| Mid-tones (`brilliance_midtones`) | `colorbalancergb.brilliance_midtones` | -60 → -0.6; 60 → 0.6 |
| Highlights (`brilliance_highlights`) | `colorbalancergb.brilliance_highlights` | -60 → -0.6; 60 → 0.6 |
| Luminance (`global_y`) | `colorbalancergb.global_Y` | -60 → -0.6; 60 → 0.6 |
| Hue (`global_h`) | `colorbalancergb.global_H` | same value |
| Chroma (`global_c`) | `colorbalancergb.global_C` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Luminance (`shadows_y`) | `colorbalancergb.shadows_Y` | -60 → -0.6; 60 → 0.6 |
| Hue (`shadows_h`) | `colorbalancergb.shadows_H` | same value |
| Chroma (`shadows_c`) | `colorbalancergb.shadows_C` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Luminance (`highlights_y`) | `colorbalancergb.highlights_Y` | -60 → -0.6; 60 → 0.6 |
| Hue (`highlights_h`) | `colorbalancergb.highlights_H` | same value |
| Chroma (`highlights_c`) | `colorbalancergb.highlights_C` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Luminance (`midtones_y`) | `colorbalancergb.midtones_Y` | -60 → -0.6; 60 → 0.6 |
| Hue (`midtones_h`) | `colorbalancergb.midtones_H` | same value |
| Chroma (`midtones_c`) | `colorbalancergb.midtones_C` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Saturation formula (`saturation_formula`) | `colorbalancergb.saturation_formula` | one of: |
| ↳ JzAzBz (2021) (`jzazbz`) | | `jzazbz` |
| ↳ UCS (2022) (`ucs`) | | `ucs` |
| Shadows fall-off (`shadows_weight`) | `colorbalancergb.shadows_weight` | 60 → 0.6; 150 → 1.5; 240 → 2.4 |
| Mask middle-grey fulcrum (`mask_grey_fulcrum`) | `colorbalancergb.mask_grey_fulcrum` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |
| Highlights fall-off (`highlights_weight`) | `colorbalancergb.highlights_weight` | 60 → 0.6; 150 → 1.5; 240 → 2.4 |
| White fulcrum (`white_fulcrum`) | `colorbalancergb.white_fulcrum` | same value |
| Contrast grey fulcrum (`grey_fulcrum`) | `colorbalancergb.grey_fulcrum` | 20 → 0.2; 50 → 0.5; 80 → 0.8 |

### Colour equalizer (`colorequal`) — darktable's colorequal

Operations: `colorequal`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Red (`hue_red`) | `colorequal.hue_red` | same value |
| Orange (`hue_orange`) | `colorequal.hue_orange` | same value |
| Yellow (`hue_yellow`) | `colorequal.hue_yellow` | same value |
| Green (`hue_green`) | `colorequal.hue_green` | same value |
| Cyan (`hue_cyan`) | `colorequal.hue_cyan` | same value |
| Blue (`hue_blue`) | `colorequal.hue_blue` | same value |
| Lavender (`hue_lavender`) | `colorequal.hue_lavender` | same value |
| Magenta (`hue_magenta`) | `colorequal.hue_magenta` | same value |
| Red (`sat_red`) | `colorequal.sat_red` | -60 → 0.4; 60 → 1.6 |
| Orange (`sat_orange`) | `colorequal.sat_orange` | -60 → 0.4; 60 → 1.6 |
| Yellow (`sat_yellow`) | `colorequal.sat_yellow` | -60 → 0.4; 60 → 1.6 |
| Green (`sat_green`) | `colorequal.sat_green` | -60 → 0.4; 60 → 1.6 |
| Cyan (`sat_cyan`) | `colorequal.sat_cyan` | -60 → 0.4; 60 → 1.6 |
| Blue (`sat_blue`) | `colorequal.sat_blue` | -60 → 0.4; 60 → 1.6 |
| Lavender (`sat_lavender`) | `colorequal.sat_lavender` | -60 → 0.4; 60 → 1.6 |
| Magenta (`sat_magenta`) | `colorequal.sat_magenta` | -60 → 0.4; 60 → 1.6 |
| Red (`bright_red`) | `colorequal.bright_red` | -60 → 0.4; 60 → 1.6 |
| Orange (`bright_orange`) | `colorequal.bright_orange` | -60 → 0.4; 60 → 1.6 |
| Yellow (`bright_yellow`) | `colorequal.bright_yellow` | -60 → 0.4; 60 → 1.6 |
| Green (`bright_green`) | `colorequal.bright_green` | -60 → 0.4; 60 → 1.6 |
| Cyan (`bright_cyan`) | `colorequal.bright_cyan` | -60 → 0.4; 60 → 1.6 |
| Blue (`bright_blue`) | `colorequal.bright_blue` | -60 → 0.4; 60 → 1.6 |
| Lavender (`bright_lavender`) | `colorequal.bright_lavender` | -60 → 0.4; 60 → 1.6 |
| Magenta (`bright_magenta`) | `colorequal.bright_magenta` | -60 → 0.4; 60 → 1.6 |
| Node placement (`hue_shift`) | `colorequal.hue_shift` | same value |
| White level (`white_level`) | `colorequal.white_level` | same value |
| Hue curve (`smoothing_hue`) | `colorequal.smoothing_hue` | same value |
| Use guided filter (`use_filter`) | `colorequal.use_filter` | same value |
| Hue analysis radius (`chroma_size`) | `colorequal.chroma_size` | same value |
| Saturation threshold (`threshold`) | `colorequal.threshold` | 6 → 0.06; 15 → 0.15; 24 → 0.24 |
| Contrast (`contrast`) | `colorequal.contrast` | same value |
| Effect radius (`param_size`) | `colorequal.param_size` | same value |

### Tone curve (`tone_curve`) — darktable's rgbcurve

Operations: `rgbcurve`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Luma (`luma_points`) | `rgbcurve.compensate_middle_grey` | from the points, see the tool's page |
| Luma (`luma_points`) | `rgbcurve.curve_nodes_0_1_x` | from the points, see the tool's page |
| Luma (`luma_points`) | `rgbcurve.curve_nodes_0_1_y` | from the points, see the tool's page |
| Luma (`luma_points`) | `rgbcurve.curve_nodes_0_2_x` | from the points, see the tool's page |
| Luma (`luma_points`) | `rgbcurve.curve_nodes_0_2_y` | from the points, see the tool's page |
| Luma (`luma_points`) | `rgbcurve.curve_num_nodes_0` | from the points, see the tool's page |

Moving no operation parameter when set alone: Preserve colours (`preserve_colour`).

Owned, moved by no control probed alone: `rgbcurve.curve_nodes_0_0_x`, `rgbcurve.curve_nodes_0_0_y`, `rgbcurve.curve_nodes_0_3_x`, `rgbcurve.curve_nodes_0_3_y`, `rgbcurve.curve_nodes_0_4_x`, `rgbcurve.curve_nodes_0_4_y`, `rgbcurve.curve_nodes_0_5_x`, `rgbcurve.curve_nodes_0_5_y`, `rgbcurve.curve_nodes_0_6_x`, `rgbcurve.curve_nodes_0_6_y`, `rgbcurve.curve_nodes_0_7_x`, `rgbcurve.curve_nodes_0_7_y`, `rgbcurve.curve_nodes_0_8_x`, `rgbcurve.curve_nodes_0_8_y`, `rgbcurve.curve_nodes_0_9_x`, `rgbcurve.curve_nodes_0_9_y`, `rgbcurve.curve_nodes_0_10_x`, `rgbcurve.curve_nodes_0_10_y`, `rgbcurve.curve_nodes_0_11_x`, `rgbcurve.curve_nodes_0_11_y`, `rgbcurve.curve_nodes_0_12_x`, `rgbcurve.curve_nodes_0_12_y`, `rgbcurve.curve_nodes_0_13_x`, `rgbcurve.curve_nodes_0_13_y`, `rgbcurve.curve_nodes_0_14_x`, `rgbcurve.curve_nodes_0_14_y`, `rgbcurve.curve_nodes_0_15_x`, `rgbcurve.curve_nodes_0_15_y`, `rgbcurve.curve_nodes_0_16_x`, `rgbcurve.curve_nodes_0_16_y`, `rgbcurve.curve_nodes_0_17_x`, `rgbcurve.curve_nodes_0_17_y`, `rgbcurve.curve_nodes_0_18_x`, `rgbcurve.curve_nodes_0_18_y`, `rgbcurve.curve_nodes_0_19_x`, `rgbcurve.curve_nodes_0_19_y`, `rgbcurve.curve_nodes_1_0_x`, `rgbcurve.curve_nodes_1_0_y`, `rgbcurve.curve_nodes_1_1_x`, `rgbcurve.curve_nodes_1_1_y`, `rgbcurve.curve_nodes_1_2_x`, `rgbcurve.curve_nodes_1_2_y`, `rgbcurve.curve_nodes_1_3_x`, `rgbcurve.curve_nodes_1_3_y`, `rgbcurve.curve_nodes_1_4_x`, `rgbcurve.curve_nodes_1_4_y`, `rgbcurve.curve_nodes_1_5_x`, `rgbcurve.curve_nodes_1_5_y`, `rgbcurve.curve_nodes_1_6_x`, `rgbcurve.curve_nodes_1_6_y`, `rgbcurve.curve_nodes_1_7_x`, `rgbcurve.curve_nodes_1_7_y`, `rgbcurve.curve_nodes_1_8_x`, `rgbcurve.curve_nodes_1_8_y`, `rgbcurve.curve_nodes_1_9_x`, `rgbcurve.curve_nodes_1_9_y`, `rgbcurve.curve_nodes_1_10_x`, `rgbcurve.curve_nodes_1_10_y`, `rgbcurve.curve_nodes_1_11_x`, `rgbcurve.curve_nodes_1_11_y`, `rgbcurve.curve_nodes_1_12_x`, `rgbcurve.curve_nodes_1_12_y`, `rgbcurve.curve_nodes_1_13_x`, `rgbcurve.curve_nodes_1_13_y`, `rgbcurve.curve_nodes_1_14_x`, `rgbcurve.curve_nodes_1_14_y`, `rgbcurve.curve_nodes_1_15_x`, `rgbcurve.curve_nodes_1_15_y`, `rgbcurve.curve_nodes_1_16_x`, `rgbcurve.curve_nodes_1_16_y`, `rgbcurve.curve_nodes_1_17_x`, `rgbcurve.curve_nodes_1_17_y`, `rgbcurve.curve_nodes_1_18_x`, `rgbcurve.curve_nodes_1_18_y`, `rgbcurve.curve_nodes_1_19_x`, `rgbcurve.curve_nodes_1_19_y`, `rgbcurve.curve_nodes_2_0_x`, `rgbcurve.curve_nodes_2_0_y`, `rgbcurve.curve_nodes_2_1_x`, `rgbcurve.curve_nodes_2_1_y`, `rgbcurve.curve_nodes_2_2_x`, `rgbcurve.curve_nodes_2_2_y`, `rgbcurve.curve_nodes_2_3_x`, `rgbcurve.curve_nodes_2_3_y`, `rgbcurve.curve_nodes_2_4_x`, `rgbcurve.curve_nodes_2_4_y`, `rgbcurve.curve_nodes_2_5_x`, `rgbcurve.curve_nodes_2_5_y`, `rgbcurve.curve_nodes_2_6_x`, `rgbcurve.curve_nodes_2_6_y`, `rgbcurve.curve_nodes_2_7_x`, `rgbcurve.curve_nodes_2_7_y`, `rgbcurve.curve_nodes_2_8_x`, `rgbcurve.curve_nodes_2_8_y`, `rgbcurve.curve_nodes_2_9_x`, `rgbcurve.curve_nodes_2_9_y`, `rgbcurve.curve_nodes_2_10_x`, `rgbcurve.curve_nodes_2_10_y`, `rgbcurve.curve_nodes_2_11_x`, `rgbcurve.curve_nodes_2_11_y`, `rgbcurve.curve_nodes_2_12_x`, `rgbcurve.curve_nodes_2_12_y`, `rgbcurve.curve_nodes_2_13_x`, `rgbcurve.curve_nodes_2_13_y`, `rgbcurve.curve_nodes_2_14_x`, `rgbcurve.curve_nodes_2_14_y`, `rgbcurve.curve_nodes_2_15_x`, `rgbcurve.curve_nodes_2_15_y`, `rgbcurve.curve_nodes_2_16_x`, `rgbcurve.curve_nodes_2_16_y`, `rgbcurve.curve_nodes_2_17_x`, `rgbcurve.curve_nodes_2_17_y`, `rgbcurve.curve_nodes_2_18_x`, `rgbcurve.curve_nodes_2_18_y`, `rgbcurve.curve_nodes_2_19_x`, `rgbcurve.curve_nodes_2_19_y`, `rgbcurve.curve_num_nodes_1`, `rgbcurve.curve_num_nodes_2`, `rgbcurve.curve_type_0`, `rgbcurve.curve_type_1`, `rgbcurve.curve_type_2`, `rgbcurve.curve_autoscale`, `rgbcurve.preserve_colors`.

### Haze removal (`hazeremoval`) — darktable's hazeremoval

Operations: `hazeremoval`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Strength (`strength`) | `hazeremoval.strength` | same value |
| Distance (`distance`) | `hazeremoval.distance` | same value |

### RGB primaries (`primaries`) — darktable's primaries

Operations: `primaries`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Red hue (`red_hue`) | `primaries.red_hue` | -110 → -1.919862; 110 → 1.919862 |
| Red purity (`red_purity`) | `primaries.red_purity` | 0.8 → 1.008; 150 → 2.5; 300 → 4 |
| Green hue (`green_hue`) | `primaries.green_hue` | -110 → -1.919862; 110 → 1.919862 |
| Green purity (`green_purity`) | `primaries.green_purity` | 0.8 → 1.008; 150 → 2.5; 300 → 4 |
| Blue hue (`blue_hue`) | `primaries.blue_hue` | -110 → -1.919862; 110 → 1.919862 |
| Blue purity (`blue_purity`) | `primaries.blue_purity` | 0.8 → 1.008; 150 → 2.5; 300 → 4 |
| Tint hue (`achromatic_tint_hue`) | `primaries.achromatic_tint_hue` | -110 → -1.919862; 110 → 1.919862 |
| Tint purity (`achromatic_tint_purity`) | `primaries.achromatic_tint_purity` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |

### Grain (`grain`) — darktable's grain

Operations: `grain`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Coarseness (`scale`) | `grain.scale` | 1300 → 6.097561; 3200 → 15.009381; 5100 → 23.921202 |
| Strength (`strength`) | `grain.strength` | same value |
| Mid-tones bias (`midtones_bias`) | `grain.midtones_bias` | same value |

### Soften (`soften`) — darktable's soften

Operations: `soften`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Size (`size`) | `soften.size` | same value |
| Saturation (`saturation`) | `soften.saturation` | same value |
| Brightness (`brightness`) | `soften.brightness` | same value |
| Mix (`amount`) | `soften.amount` | same value |

### Vignetting (`vignette`) — darktable's vignette

Operations: `vignette`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Fall-off start (`scale`) | `vignette.scale` | same value |
| Fall-off radius (`falloff_scale`) | `vignette.falloff_scale` | same value |
| Brightness (`brightness`) | `vignette.brightness` | same value |
| Saturation (`saturation`) | `vignette.saturation` | same value |
| Horizontal centre (`center_x`) | `vignette.center_x` | same value |
| Vertical centre (`center_y`) | `vignette.center_y` | same value |
| Shape (`shape`) | `vignette.shape` | same value |
| Automatic ratio (`autoratio`) | `vignette.autoratio` | same value |
| Width/height ratio (`whratio`) | `vignette.whratio` | same value |

Only their default ported: Dithering (`dithering`).

Owned, moved by no control probed alone: `vignette.dithering`, `vignette.unbound`.

### Crop (`crop`) — darktable's crop

Operations: `crop`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Left (`cx`) | `crop.cx` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Right (`cw`) | `crop.cw` | 20 → 0.8; 50 → 0.5; 79 → 0.21 |
| Top (`cy`) | `crop.cy` | 20 → 0.2; 50 → 0.5; 79 → 0.79 |
| Bottom (`ch`) | `crop.ch` | 20 → 0.8; 50 → 0.5; 79 → 0.21 |
| Aspect's first term (`ratio_d`) | `crop.ratio_d` | same value |
| Aspect's second term (`ratio_n`) | `crop.ratio_n` | same value |

### Tones (`tones`) — no darktable module

Operations: `tones`.

| Control | darktable parameter | Value |
| --- | --- | --- |
| Highlights (`highlights`) | `tones.highlights` | same value |
| Shadows (`shadows`) | `tones.shadows` | same value |
| Whites (`whites`) | `tones.whites` | same value |
| Blacks (`blacks`) | `tones.blacks` | same value |
