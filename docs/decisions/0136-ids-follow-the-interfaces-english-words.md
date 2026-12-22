# 0136. Ids follow the interface's English words

## Context

A tool's, control's and option's id is what a person types and reads outside the panel: `apertrust-cli edit --set TOOL.CONTROL`, the names `.apxmp` stores, action and shortcut ids (`tool-<tool>-control-<control>`, [0098](0098-actions-and-shortcuts-after-darktable.md)), the Fluent message ids translators read, and test and invariant names. The ids built so far are darktable's operation and parameter names ([0028](0028-tools-bound-to-operations.md)): Rotate and Perspective is `ashift`, Global chroma `colorbalancergb.chroma_global`, and the tone equalizer's −4 EV band `toneequal.shadows`, a band darktable calls mid-tones. Every label decided since (decisions 27, 134, 135 and the pages of Apertrust's own design) widens the gap. Nothing is released, so no edit needs keeping. Operations and their parameters never appear in the interface, and their names are what tie each port to darktable's source.

## Decision

**Every tool, control and option id is its English label in snake_case, in British spelling, the source language.** Tabs, groups, pickers, cursors, preset rows, view coordinates, end items and actions take their labels' words the same way. So does everything built from an id:

- `--set` and `--reset`
- `.apxmp`'s names
- action and shortcut ids
- Fluent message ids
- test and invariant names that carry an id

**Operations keep darktable's names:** an operation's id, its parameters and their choices, so `--param OP.PARAM`, `--skip OP`, `crates/op/<id>`, manifests, schemas, port specs, `Setting` and the golden cases are unchanged. A binding maps the tool's ids to them.

**Until the first release, a label change renames its id in the same change:** the definition, the Fluent ids in every locale, the tests, the docs. There is no migration and no `RETIRED` entry. **From the first release an id is permanent:** a rename then needs a tool version and a migration (`docs/tools/README.md`, Edits), and the label may then move away from its id.

**From a label to an id:**

1. Lower case; each run of characters other than a to z and 0 to 9 becomes one underscore, none at the ends: `Raw Black/White Point` → `raw_black_white_point`, `Fall-off start` → `fall_off_start`.
2. A possessive `'s` is dropped (`Aspect's first term` → `aspect_first_term`). `&` and `+` read "and". "a", "an" and "the" are dropped, except for a label that is one letter (`A (incandescent)` → `a`). A tab labelled by one letter takes the word it stands for (Colour Calibration's R, G and B stay `red`, `green` and `blue`).
3. A note in parentheses or after a dash is dropped (`Adobe RGB (compatible)` → `adobe_rgb`, `F1 (Daylight 6430 K) – medium CRI` → `f1`), unless it is what tells two apart (`RCD (dual)` → `rcd_dual`, `Lens shift (vertical)` → `lens_shift_vertical`).
4. An id starts with a letter (`is_id`), so a label that starts with a number or a sign puts its first word before it, the sign spelled: `−8 EV` → `ev_minus_8`, `+0 EV` → `ev_0`, `2 px` → `px_2`, `8-bit output` → `output_8_bit`, `Rotate −90°` → `rotate_minus_90`.
5. **A label repeated within one tool** takes the control's full name, the name its action and tooltip show: `Hue: red` → `hue_red`, `Red, input R` → `red_input_r`, `Shadows chroma` → `shadows_chroma`. Two options of one label, Demosaic's Bayer and X-Trans passthroughs, take `_x_trans` on the X-Trans one.
6. **The label is the one decided,** where a decided page renames it before it is built (White Balance's Light, decision 27; decision 134's words; Colour Balance, decision 135), and the one an upright photo shows, where a label changes with the photo (Rotate and Perspective's lens shifts).
7. **A method's ids carry the method's prefix,** where one tool holds several methods' pages that share labels: Dynamic Range's AgX page `agx_white_point`, `agx_contrast`, `agx_look`, its options excepted ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)).

**What keeps its own names:**

- **Utilities:** their ids already are their titles (`scopes`, `history`, `collections`, `info`, `styles`, `metadata`, `export`, `import`). Their rows keep their ids: the Metadata tool's name the standard's field each shows ([0110](0110-the-metadata-tool-groups-after-exif-and-iptc-metadata-as-values-beside-the-edit.md)), and Export's and Import's setting rows name their settings keys.
- **Settings keys** under `export.*`, `import.*` and every other table keep decision 43's scheme, grouped dotted paths a person reads in `settings.toml`, moved by the file's version ([0043](0043-settings-and-apertrusts-folders.md), [0095](0095-the-windows-parts-named-by-their-role.md)). A tool's own settings, `tools.<tool>.<setting>`, take the tool's new id and their label's words as a control does: `tools.channelmixerrgb.*` → `tools.colour_calibration.*`, `tools.exposure.target` → `tools.exposure.picker_target`.
- **darktable's words stay findable:** Find Tool… and the Tools panel's search match darktable's module names and aliases, and each tool's page maps its ids to darktable's parameters.
- **White Balance's camera presets** (`CAMERA_PRESETS`) already follow darktable's preset names.

**Built:** every tool's ids follow its labels, as the tables below list them. The tables' Now column gives the ids they replaced. The change covers:

- the tool, control, option, tab and group ids
- the `--set TOOL.CONTROL` names
- `.apxmp`'s names
- the `tool-<tool>-…` action ids
- the Fluent message ids of the four locales
- the `tools.<tool>.*` settings keys
- the files of the workspaces, presets and styles

AgX's ids sit under the tool `dynamic_range` and the prefix `agx_` of its method ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)).

### The rename

The 22 built processing tools hold 463 ids: 22 tools, 253 controls and view coordinates, and 188 options. 299 change: 13 tools, 201 controls and 85 options, and 14 tabs and groups. Each tool below lists the ids that change. Every id not listed keeps its name. ¹ marks a label decided and not yet built (decisions 27, 134 and 135). ² marks a label repeated in the tool, so its full name or its note decides (rule 5 or 3).

#### Raw Black/White Point

Tool: `rawprepare` → `raw_black_white_point`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Black level 0 | `raw_black_level_separate_0` | `black_level_0` |
| Black level 1 | `raw_black_level_separate_1` | `black_level_1` |
| Black level 2 | `raw_black_level_separate_2` | `black_level_2` |
| Black level 3 | `raw_black_level_separate_3` | `black_level_3` |
| White point | `raw_white_point` | `white_point` |
| Flat field correction | `flat_field` | `flat_field_correction` |
| ↳ Disabled | `off` | `disabled` |
| ↳ Embedded GainMap | `embedded` | `embedded_gainmap` |

#### Highlight Reconstruction

Tool: `highlights` → `highlight_reconstruction`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Method | `mode` | `method` |
| ↳ Inpaint opposed | `opposed` | `inpaint_opposed` |
| ↳ Reconstruct in LCh | `lch` | `reconstruct_in_lch` |
| ↳ Clip highlights | `clip` | `clip_highlights` |
| ↳ Segmentation based | `segments` | `segmentation_based` |
| ↳ Guided laplacians | `laplacian` | `guided_laplacians` |
| Clipping threshold | `clip` | `clipping_threshold` |
| Rebuild | `recovery` | `rebuild` |
| Inpaint a flat colour | `solid_color` | `inpaint_flat_colour` |
| Diameter of reconstruction | `scales` | `diameter_of_reconstruction` |

#### Demosaic

Tool: `demosaic`, unchanged.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Method | `demosaicing_method` | `method` |
| ↳ Passthrough (monochrome)² | `passthrough_monochrome` | `passthrough` |
| ↳ Photosite colour (debug)² | `photosite_color` | `photosite_colour` |
| ↳ Markesteijn 1-pass | `markesteijn` | `markesteijn_1_pass` |
| ↳ Markesteijn 3-pass² | `markesteijn_3` | `markesteijn_3_pass` |
| ↳ Frequency domain chroma | `fdc` | `frequency_domain_chroma` |
| ↳ Markesteijn 3-pass (dual)² | `markesteijn_3_dual` | `markesteijn_3_pass_dual` |
| ↳ Passthrough (monochrome)² | `passthrough_monochrome_xtrans` | `passthrough_x_trans` |
| ↳ Photosite colour (debug)² | `photosite_color_xtrans` | `photosite_colour_x_trans` |
| Dual threshold | `dual_thrs` | `dual_threshold` |
| Edge threshold | `median_thrs` | `edge_threshold` |
| ↳ Refine & medians | `refine_medians` | `refine_and_medians` |
| ↳ 2x refine + medians | `refine_2x_medians` | `refine_2x_and_medians` |
| Colour smoothing | `color_smoothing` | `colour_smoothing` |
| ↳ Disabled | `off` | `disabled` |
| ↳ Three times | `three` | `three_times` |
| ↳ Four times | `four` | `four_times` |
| ↳ Five times | `five` | `five_times` |
| Match greens | `green_eq` | `match_greens` |
| ↳ Disabled | `no` | `disabled` |
| ↳ Local average | `local` | `local_average` |
| ↳ Full average | `full` | `full_average` |
| ↳ Full and local average | `both` | `full_and_local_average` |
| Capture sharpen | `cs_enabled` | `capture_sharpen` |
| Iterations | `cs_iter` | `iterations` |
| Radius | `cs_radius` | `radius` |
| Contrast sensitivity | `cs_thrs` | `contrast_sensitivity` |
| Corner boost | `cs_boost` | `corner_boost` |
| Sharp centre | `cs_center` | `sharp_centre` |

#### AgX

Tool: `agx` → `dynamic_range`, AgX its method `agx` ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)). Its labels are its page's of Apertrust's own ([0141](0141-agxs-page-as-redesigned-tones-and-colours.md)), renamed with that page, and every id of the page takes the method's prefix, `agx_`, its options excepted.

| Control or option | Now | Becomes |
| --- | --- | --- |
| White point | `range_white_relative_ev` | `agx_white_point` |
| Black point | `range_black_relative_ev` | `agx_black_point` |
| Contrast | `curve_contrast_around_pivot` | `agx_contrast` |
| Highlight roll-off | `curve_shoulder_power` | `agx_highlight_roll_off` |
| Shadow roll-off | `curve_toe_power` | `agx_shadow_roll_off` |
| Gain | `look_slope` | `agx_gain` |
| Shadow lift | `look_lift` | `agx_shadow_lift` |
| Brightness | `look_brightness` | `agx_brightness` |
| Subject exposure | `curve_pivot_x` | `agx_subject_exposure` |
| Subject brightness | `curve_pivot_y_linear_output` | `agx_subject_brightness` |
| Highlights start | `curve_linear_ratio_above_pivot` | `agx_highlights_start` |
| Shadows start | `curve_linear_ratio_below_pivot` | `agx_shadows_start` |
| Output white | `curve_target_display_white_ratio` | `agx_output_white` |
| Output black | `curve_target_display_black_ratio` | `agx_output_black` |
| Keep S-shape | `auto_gamma` | `agx_keep_s_shape` |
| Fit margin | `dynamic_range_scaling` | `agx_fit_margin` |
| Saturation | `look_saturation` | `agx_saturation` |
| Keep hues | `look_original_hue_mix_ratio` | `agx_keep_hues` |
| Colour adjustments | `disable_primaries_adjustments` | `agx_colour_adjustments` |
| Red fade² | `red_inset` | `agx_red_fade` |
| Red hue shift² | `red_rotation` | `agx_red_hue_shift` |
| Green fade² | `green_inset` | `agx_green_fade` |
| Green hue shift² | `green_rotation` | `agx_green_hue_shift` |
| Blue fade² | `blue_inset` | `agx_blue_fade` |
| Blue hue shift² | `blue_rotation` | `agx_blue_hue_shift` |
| Reverse all | `completely_reverse_primaries` | `agx_reverse_all` |
| Restore all | `master_outset_ratio` | `agx_restore_all` |
| Hue back all | `master_unrotation_ratio` | `agx_hue_back_all` |
| Red restore² | `red_outset` | `agx_red_restore` |
| Red hue back² | `red_unrotation` | `agx_red_hue_back` |
| Green restore² | `green_outset` | `agx_green_restore` |
| Green hue back² | `green_unrotation` | `agx_green_hue_back` |
| Blue restore² | `blue_outset` | `agx_blue_restore` |
| Blue hue back² | `blue_unrotation` | `agx_blue_hue_back` |

`curve_gamma` (Curve gamma) becomes `agx_curve_gamma`, and `base_primaries` becomes `agx_base_primaries`, its options keeping theirs. Colour adjustments' id names what the row shows. Its stored value is the inverse, darktable's.

- **Tabs:** `settings` → `agx_tones` and `primaries` → `agx_colours`.
- **Groups:** `advanced_curve_parameters` → `agx_curve`, `look` → `agx_look`, `before_tone_mapping` → `agx_before_curve` and `after_tone_mapping` → `agx_after_curve`.
- **Line:** `auto_tune_levels` → `agx_fit_to_photo`.
- **Gone:** `input_exposure_range`, `basic_curve_parameters` and `show_curve`.
- **Preset row:** `agx_colour_style`, with the options `default`, `blender_like`, `blender_like_punchy`, `sigmoid_like`, `sigmoid_like_smooth`, `smooth` and `unmodified`. It replaces Reset primaries' menu `reset_primaries` and its actions `primaries_blender_like`, `primaries_smooth` and `primaries_unmodified`.
- **Pickers:** they take their controls' ids (`white` → `agx_white_point`, `black` → `agx_black_point`, `pivot` → `agx_subject_exposure`, `pivot_output` → `agx_subject_brightness`), and `range` becomes `agx_fit_to_photo`.
- **Warnings:** they take their rows' ids (`shoulder` → `agx_highlight_roll_off`, `toe` → `agx_shadow_roll_off`).
- **Actions:** `read_exposure` → `agx_match_exposure` and `set_from_above` → `agx_copy_from_before`.

#### Input Colour Profile

Tool: `colorin` → `input_colour_profile`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Input profile | `type` | `input_profile` |
| ↳ Standard colour matrix | `standard_matrix` | `standard_colour_matrix` |
| ↳ Linear Rec709 RGB | `lin_rec709` | `linear_rec709_rgb` |
| ↳ Rec709 RGB | `rec709` | `rec709_rgb` |
| ↳ Linear Rec2020 RGB | `lin_rec2020` | `linear_rec2020_rgb` |
| ↳ PQ Rec2020 RGB | `pq_rec2020` | `pq_rec2020_rgb` |
| ↳ HLG Rec2020 RGB | `hlg_rec2020` | `hlg_rec2020_rgb` |
| ↳ PQ P3 RGB | `pq_p3` | `pq_p3_rgb` |
| ↳ HLG P3 RGB | `hlg_p3` | `hlg_p3_rgb` |
| ↳ Display P3 RGB | `display_p3` | `display_p3_rgb` |
| ↳ Linear ProPhoto RGB | `prophoto_rgb` | `linear_prophoto_rgb` |
| ↳ Linear XYZ | `xyz` | `linear_xyz` |
| ↳ Linear infrared BGR | `infrared` | `linear_infrared_bgr` |
| Working profile | `type_work` | `working_profile` |
| ↳ Linear Rec709 RGB | `lin_rec709` | `linear_rec709_rgb` |
| ↳ Rec709 RGB | `rec709` | `rec709_rgb` |
| ↳ Linear Rec2020 RGB | `lin_rec2020` | `linear_rec2020_rgb` |
| ↳ PQ Rec2020 RGB | `pq_rec2020` | `pq_rec2020_rgb` |
| ↳ HLG Rec2020 RGB | `hlg_rec2020` | `hlg_rec2020_rgb` |
| ↳ PQ P3 RGB | `pq_p3` | `pq_p3_rgb` |
| ↳ HLG P3 RGB | `hlg_p3` | `hlg_p3_rgb` |
| ↳ Display P3 RGB | `display_p3` | `display_p3_rgb` |
| ↳ Linear ProPhoto RGB | `prophoto_rgb` | `linear_prophoto_rgb` |
| Gamut clipping | `normalize` | `gamut_clipping` |
| ↳ Linear Rec709 RGB | `lin_rec709` | `linear_rec709_rgb` |
| ↳ Linear Rec2020 RGB | `lin_rec2020` | `linear_rec2020_rgb` |

#### Output Colour Profile

Tool: `colorout` → `output_colour_profile`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Export profile | `type` | `export_profile` |
| ↳ Linear Rec709 RGB | `lin_rec709` | `linear_rec709_rgb` |
| ↳ Rec709 RGB | `rec709` | `rec709_rgb` |
| ↳ Linear Rec2020 RGB | `lin_rec2020` | `linear_rec2020_rgb` |
| ↳ PQ Rec2020 RGB | `pq_rec2020` | `pq_rec2020_rgb` |
| ↳ HLG Rec2020 RGB | `hlg_rec2020` | `hlg_rec2020_rgb` |
| ↳ PQ P3 RGB | `pq_p3` | `pq_p3_rgb` |
| ↳ HLG P3 RGB | `hlg_p3` | `hlg_p3_rgb` |
| ↳ Display P3 RGB | `display_p3` | `display_p3_rgb` |
| ↳ Linear ProPhoto RGB | `prophoto_rgb` | `linear_prophoto_rgb` |

#### White Balance¹

Tool: `temperature` → `white_balance`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Light¹ | `preset` | `light` |
| ↳ Pick an area…¹ | `spot` | `picked_area` |
| ↳ Custom¹ | `user` | `custom` |
| ↳ Calibration reference¹ | `d65` | `calibration_reference` |
| Emerald | `various` | `emerald` |

Groups: `channel_coefficients` → `raw_multipliers`¹.

The preset row that shows Light, `settings` before, shares its label with the stored control: it becomes `light_presets`, the control `light`. `as_shot_to_reference` goes with the move to darktable's master (decision 27); the page's new ids are `auto` and `from_colour_calibration` among Light's options and the control `prepare_for_colour_calibration` (`late_correction`). The camera presets' ids (`CAMERA_PRESETS`) already follow darktable's names.

#### Rotate and Perspective

Tool: `ashift` → `rotate_and_perspective`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Automatic cropping | `cropmode` | `automatic_cropping` |
| Lens shift (vertical)² | `lensshift_v` | `lens_shift_vertical` |
| Lens shift (horizontal)² | `lensshift_h` | `lens_shift_horizontal` |
| Lens model | `mode` | `lens_model` |
| Focal length | `f_length` | `focal_length` |
| Aspect adjust | `aspect` | `aspect_adjust` |
| Left edge | `cl` | `left_edge` |
| Right edge | `cr` | `right_edge` |
| Top edge | `ct` | `top_edge` |
| Bottom edge | `cb` | `bottom_edge` |

Rotate and Perspective's lens shifts swap labels on a flipped photo; their ids follow the labels on an upright one.

#### Orientation

Tool: `flip` → `orientation`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Transform | `orientation` | `transform` |
| ↳ Autodetect | `auto` | `autodetect` |
| ↳ No rotation | `none` | `no_rotation` |
| ↳ Rotate −90°² | `rotate_cw_90` | `rotate_minus_90` |
| ↳ Rotate 90° | `rotate_ccw_90` | `rotate_90` |
| Rotate 90° anticlockwise (button) | `rotate_ccw` | `rotate_90_anticlockwise` |
| Rotate 90° clockwise (button) | `rotate_cw` | `rotate_90_clockwise` |

#### Exposure

Tool: `exposure`, unchanged.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Undo exposure compensation | `camera_bias` | `undo_exposure_compensation` |
| Undo highlight protection | `compensate_hilite_pres` | `undo_highlight_protection` |
| Meter at | `deflicker_percentile` | `meter_at` |
| Place at | `deflicker_target_level` | `place_at` |
| Black level correction | `black_level` | `black_level_correction` |

#### Colour Calibration

Tool: `channelmixerrgb` → `colour_calibration`. Light's new option is `from_white_balance` (decision 27).

| Control or option | Now | Becomes |
| --- | --- | --- |
| Method¹ | `adaptation` | `method` |
| ↳ Best (CAT16)¹ | `cat16` | `best` |
| ↳ Classic (Bradford)¹ | `linear_bradford` | `classic` |
| ↳ Original (Bradford)¹ | `non_linear_bradford` | `original` |
| ↳ Simple (XYZ)¹ | `xyz` | `simple` |
| Light¹ | `illuminant` | `light` |
| ↳ No correction (D50)¹ | `pipeline` | `no_correction` |
| ↳ Tungsten¹ | `a` | `tungsten` |
| ↳ Daylight¹ | `d` | `daylight` |
| ↳ Equal energy¹ | `e` | `equal_energy` |
| ↳ Fluorescent¹ | `f` | `fluorescent` |
| ↳ Black body¹ | `planckian` | `black_body` |
| ↳ As shot¹ | `camera` | `as_shot` |
| Fluorescent type¹ | `illum_fluo` | `fluorescent_type` |
| LED type¹ | `illum_led` | `led_type` |
| Gamut compression | `gamut` | `gamut_compression` |
| Clip out-of-range colours¹ | `clip` | `clip_out_of_range_colours` |
| Red, from red¹² | `red_r` | `red_from_red` |
| Red, from green¹² | `red_g` | `red_from_green` |
| Red, from blue¹² | `red_b` | `red_from_blue` |
| Red, balanced¹² | `red_normalise` | `red_balanced` |
| Green, from red¹² | `green_r` | `green_from_red` |
| Green, from green¹² | `green_g` | `green_from_green` |
| Green, from blue¹² | `green_b` | `green_from_blue` |
| Green, balanced¹² | `green_normalise` | `green_balanced` |
| Blue, from red¹² | `blue_r` | `blue_from_red` |
| Blue, from green¹² | `blue_g` | `blue_from_green` |
| Blue, from blue¹² | `blue_b` | `blue_from_blue` |
| Blue, balanced¹² | `blue_normalise` | `blue_balanced` |
| Colourfulness, red¹² | `colourfulness_r` | `colourfulness_red` |
| Colourfulness, green¹² | `colourfulness_g` | `colourfulness_green` |
| Colourfulness, blue¹² | `colourfulness_b` | `colourfulness_blue` |
| Colourfulness, balanced¹² | `colourfulness_normalise` | `colourfulness_balanced` |
| Brightness, red¹² | `brightness_r` | `brightness_red` |
| Brightness, green¹² | `brightness_g` | `brightness_green` |
| Brightness, blue¹² | `brightness_b` | `brightness_blue` |
| Brightness, balanced¹² | `brightness_normalise` | `brightness_balanced` |
| Black & white, red¹² | `grey_r` | `black_and_white_red` |
| Black & white, green¹² | `grey_g` | `black_and_white_green` |
| Black & white, blue¹² | `grey_b` | `black_and_white_blue` |
| Black & white, balanced¹² | `grey_normalise` | `black_and_white_balanced` |

The picker: `illuminant` → `light`¹, its cursor with it.

Tabs and groups: the tabs `cat` → `adaptation`¹ and `grey` → `black_and_white`¹, the collapsible `colour_checker` → `calibrate_with_colour_checker`.

#### Tone Equalizer

Tool: `toneequal` → `tone_equalizer`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| −8 EV | `noise` | `ev_minus_8` |
| −7 EV | `ultra_deep_blacks` | `ev_minus_7` |
| −6 EV | `deep_blacks` | `ev_minus_6` |
| −5 EV | `blacks` | `ev_minus_5` |
| −4 EV | `shadows` | `ev_minus_4` |
| −3 EV | `midtones` | `ev_minus_3` |
| −2 EV | `highlights` | `ev_minus_2` |
| −1 EV | `whites` | `ev_minus_1` |
| +0 EV | `speculars` | `ev_0` |
| Curve smoothing | `smoothing` | `curve_smoothing` |
| Zone shift¹ | `exposure_boost` | `zone_shift` |
| Zone spread¹ | `contrast_boost` | `zone_spread` |
| Brightness from¹ | `method` | `brightness_from` |
| ↳ HSV value / RGB max | `hsv_value` | `hsv_value_rgb_max` |
| Preserve details | `details` | `preserve_details` |
| ↳ Off¹ | `none` | `off` |
| ↳ Half, guided¹ | `averaged_guided_filter` | `half_guided` |
| ↳ Full, guided¹ | `guided_filter` | `full_guided` |
| ↳ Half¹ | `averaged_eigf` | `half` |
| ↳ Full¹ | `eigf` | `full` |
| Smoothing passes¹ | `iterations` | `smoothing_passes` |
| Smoothing size¹ | `blending` | `smoothing_size` |
| Follow edges¹ | `feathering` | `follow_edges` |
| Zone steps¹ | `quantization` | `zone_steps` |

Tabs and groups: tab `masking` → `zones`. The bands' ids name their EV (rule 4), where darktable's parameter names are a band off its own words below −2 EV (`shadows` is the −4 EV band).

#### Colour Balance¹

Tool: `colorbalancergb` → `colour_balance`. Its labels are its page's of Apertrust's own ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)), renamed with that page.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Hue shift | `hue_angle` | `hue_shift` |
| Chroma¹ | `chroma_global` | `chroma` |
| By tone › Chroma › Mid-tones¹² | `chroma_midtones` | `chroma_mid_tones` |
| Saturation¹ | `saturation_global` | `saturation` |
| By tone › Saturation › Mid-tones¹² | `saturation_midtones` | `saturation_mid_tones` |
| Brightness¹ | `brilliance_global` | `brightness` |
| By tone › Brightness › Shadows¹² | `brilliance_shadows` | `brightness_shadows` |
| By tone › Brightness › Mid-tones¹² | `brilliance_midtones` | `brightness_mid_tones` |
| By tone › Brightness › Highlights¹² | `brilliance_highlights` | `brightness_highlights` |
| Global luminance¹² | `global_y` | `global_luminance` |
| Global hue¹² | `global_h` | `global_hue` |
| Global chroma¹² | `global_c` | `global_chroma` |
| Shadows luminance¹² | `shadows_y` | `shadows_luminance` |
| Shadows hue¹² | `shadows_h` | `shadows_hue` |
| Shadows chroma¹² | `shadows_c` | `shadows_chroma` |
| Mid-tones luminance¹² | `midtones_y` | `mid_tones_luminance` |
| Mid-tones hue¹² | `midtones_h` | `mid_tones_hue` |
| Mid-tones chroma¹² | `midtones_c` | `mid_tones_chroma` |
| Highlights luminance¹² | `highlights_y` | `highlights_luminance` |
| Highlights hue¹² | `highlights_h` | `highlights_hue` |
| Highlights chroma¹² | `highlights_c` | `highlights_chroma` |
| ↳ UCS 22¹ | `ucs` | `ucs_22` |
| Shadows fall-off | `shadows_weight` | `shadows_fall_off` |
| Mid-tones centre¹ | `mask_grey_fulcrum` | `mid_tones_centre` |
| Highlights fall-off | `highlights_weight` | `highlights_fall_off` |
| White point¹ | `white_fulcrum` | `white_point` |
| Contrast pivot¹ | `grey_fulcrum` | `contrast_pivot` |

`vibrance`, `contrast`, `chroma_shadows`, `chroma_highlights`, `saturation_shadows`, `saturation_highlights` and `saturation_formula` keep their ids. Tabs and groups: tab `four_ways` → `colour_grading`, tab `masks` → `zones`; groups `by_tone`, `hue_shift_and_contrast`, `tonal_ranges` and `white_and_pivot` in place of darktable's sections. The pickers take their controls' ids (`midtones_hue` → `mid_tones_hue`, `white_fulcrum` → `white_point`, `grey_fulcrum` → `contrast_pivot`), with the one-shot `fit_white_point`, and the views are `shadows`, `mid_tones` and `highlights`.

#### Curves¹

Tool: `curves`, its ids decided with its page ([0135](0135-colour-balance-and-filmic-named-without-rgb.md), [0140](0140-one-tool-over-several-instances-of-one-operation.md)). A row repeated on several tabs takes its full name (rule 5).

| Control or option | Id |
| --- | --- |
| Luma, RGB, Red, Green, Blue¹ | `luma`, `rgb`, `red`, `green`, `blue` |
| Curve shape¹², one a tab | `luma_curve_shape`, `rgb_curve_shape`, `red_curve_shape`, `green_curve_shape`, `blue_curve_shape`: `smooth`, `balanced`, `no_overshoot` |
| Middle grey in the centre¹², one an instance | `luma_middle_grey_in_centre`, `rgb_middle_grey_in_centre`, and `channels_middle_grey_in_centre`, "Channels' middle grey in the centre", shared by Red, Green and Blue |
| Preserve colours, with no row | `preserve_colours` |

Its pickers are `point` and `area`.

#### Haze Removal

Tool: `hazeremoval` → `haze_removal`.

No control or option changes.

#### Colour Equalizer

Tool: `colorequal` → `colour_equalizer`. Its labels are its page's in photographers' words ([0134](0134-mask-names-only-a-layers-mask-a-tools-tonal-map-is-zones.md), rule 5), renamed with them.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Red hue² | `hue_red` | `red_hue` |
| Orange hue² | `hue_orange` | `orange_hue` |
| Yellow hue² | `hue_yellow` | `yellow_hue` |
| Green hue² | `hue_green` | `green_hue` |
| Cyan hue² | `hue_cyan` | `cyan_hue` |
| Blue hue² | `hue_blue` | `blue_hue` |
| Purple hue² | `hue_lavender` | `purple_hue` |
| Magenta hue² | `hue_magenta` | `magenta_hue` |
| Red saturation² | `sat_red` | `red_saturation` |
| Orange saturation² | `sat_orange` | `orange_saturation` |
| Yellow saturation² | `sat_yellow` | `yellow_saturation` |
| Green saturation² | `sat_green` | `green_saturation` |
| Cyan saturation² | `sat_cyan` | `cyan_saturation` |
| Blue saturation² | `sat_blue` | `blue_saturation` |
| Purple saturation² | `sat_lavender` | `purple_saturation` |
| Magenta saturation² | `sat_magenta` | `magenta_saturation` |
| Red lightness² | `bright_red` | `red_lightness` |
| Orange lightness² | `bright_orange` | `orange_lightness` |
| Yellow lightness² | `bright_yellow` | `yellow_lightness` |
| Green lightness² | `bright_green` | `green_lightness` |
| Cyan lightness² | `bright_cyan` | `cyan_lightness` |
| Blue lightness² | `bright_blue` | `blue_lightness` |
| Purple lightness² | `bright_lavender` | `purple_lightness` |
| Magenta lightness² | `bright_magenta` | `magenta_lightness` |
| Range shift | `hue_shift` | `range_shift` |
| Curve smoothing | `smoothing_hue` | `curve_smoothing` |
| White point | `white_level` | `white_point` |
| Follow colour areas | `use_filter` | `follow_colour_areas` |
| Hue radius | `chroma_size` | `hue_radius` |
| Saturation threshold | `threshold` | `saturation_threshold` |
| Threshold sharpness | `contrast` | `threshold_sharpness` |
| Effect radius | `param_size` | `effect_radius` |

Every control changes. Tabs: `brightness` → `lightness`; `hue`, `saturation` and the group `options` keep theirs. White point's picker takes its control's id, `white_level` → `white_point`, and the views planned with the show-mask quads are `weighting` and `changes`.

#### Primaries

Tool: `primaries`, unchanged (the tool is named Primaries, decision 0135).

| Control or option | Now | Becomes |
| --- | --- | --- |
| Tint hue | `achromatic_tint_hue` | `tint_hue` |
| Tint purity | `achromatic_tint_purity` | `tint_purity` |

#### Grain

Tool: `grain`, unchanged.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Coarseness | `scale` | `coarseness` |
| Mid-tones bias | `midtones_bias` | `mid_tones_bias` |

#### Soften

Tool: `soften`, unchanged.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Mix | `amount` | `mix` |

#### Vignetting

Tool: `vignette` → `vignetting`.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Fall-off start | `scale` | `fall_off_start` |
| Fall-off radius | `falloff_scale` | `fall_off_radius` |
| Horizontal centre | `center_x` | `horizontal_centre` |
| Vertical centre | `center_y` | `vertical_centre` |
| Automatic ratio | `autoratio` | `automatic_ratio` |
| Width/height ratio | `whratio` | `width_height_ratio` |
| ↳ 8-bit output | `output_8bit` | `output_8_bit` |
| ↳ 16-bit output | `output_16bit` | `output_16_bit` |

#### Crop

Tool: `crop`, unchanged.

| Control or option | Now | Becomes |
| --- | --- | --- |
| Left | `cx` | `left` |
| Right | `cw` | `right` |
| Top | `cy` | `top` |
| Bottom | `ch` | `bottom` |
| Aspect's first term | `ratio_d` | `aspect_first_term` |
| Aspect's second term | `ratio_n` | `aspect_second_term` |

The Aspect ratio preset row, `aspect`, becomes `aspect_ratio`. Its options are never stored. They become `ratio_` and the ratio their label shows where it has one:

- `print_10_8` → `ratio_6_5`
- `ratio_45_35` → `ratio_9_7`
- `letter` → `ratio_22_17`
- `iso_216` → `ratio_sqrt2_1`
- `golden_cut` → `ratio_phi_1`
- `widescreen` → `ratio_1_85_1`
- `cinemascope` → `ratio_2_35_1`
- `ratio_21_9` → `ratio_2_37_1`
- `anamorphic` → `ratio_2_39_1`
- `xpan` → `ratio_65_24`
- `panorama` → `ratio_3_1`

`freehand`, `original_image` and `square` are unchanged.

#### Tones

Tool: `tones`, unchanged.

No control or option changes.

## Options considered

- **Keep darktable's ids.** This is traceable to darktable's history. But a person types `colorbalancergb.chroma_global` for Global chroma and `toneequal.shadows` for a band labelled −4 EV. Every page needs a table from its labels to its ids, and the gap grows with each redesign. Traceability belongs to the operations, which keep darktable's names.
- **Rename the labels only, ids frozen.** The same gap, made permanent by the first release.
- **Rename operations and their parameters too.** They never appear in the interface; their names tie each port to darktable's source, its port spec, its golden cases and the import of darktable's edits. Renaming them costs that link and gives no reader anything.
- **Rename after the first release.** The same result, with a tool version and a migration for every tool.

## Consequences

- **Decisions 2, 4, 28, 30, 98, 134 and 135** say ids follow the labels; each tool page's controls table gives its ids and the operation parameters they bind.
- **A redesign that relabels a tool or a control renames its ids in the same pull request,** until the first release: White Balance and Colour Calibration's page, the Tone Equalizer's, Colour Balance's, Primaries, the Colour Equalizer's, Curves, AgX's and Dynamic Range.
- **The rename is one mechanical pull request,** a commit per piece:
  1. `apertrust-tools`: every definition's ids by the table, the `pub const` names and the bindings' maps from them to the operations' parameters; the tests and invariant tests that name ids; `apertrust_tools::messages` unchanged.
  2. `crates/ui/locales/*/tools.ftl` and `ui.ftl` in the four locales, with every message id built from an id. The same step covers:

     - `data/settings.schema.toml`'s `tools.<tool>.*` keys and their statics
     - `data/workspaces/*.toml`'s tool lists
     - the built-in styles in `data/styles/*.apstyle`
     - the app's registry defaults (`[keys]`) and any code naming a tool or control id
     - the CLI's examples and tests
     - the golden harness where it names a tool (`pipeline --off TOOL`)
     - the corpus sidecars and test fixtures holding `.apxmp`
  3. The docs: These are `docs/tools/*.md` (each page's controls table and design choices; a page's file already follows the tool's English name), `docs/crates.md`, `docs/gui.md`, `docs/engine.md`, `docs/history.md`, `docs/cursors.md`, `docs/pickers.md` and `docs/contributing/new-processing-tool.md`. The README's and the standards' examples change too. So does the table above, which then says the rename is built.
- **Checked by** Four checks:

  - `cargo test --workspace` (the message-id test, the definitions' `check`, every invariant)
  - `tools/check-ui-strings.sh`
  - the golden checks and `pipeline` (the render unchanged, byte for byte)
  - a grep that no old id remains outside operations. It looks for each old tool id as a word in `crates/tools`, `crates/app`, `crates/cli`, `crates/ui/locales`, `data/` and `docs/tools/`, then for each old control id in its tool's file and messages. The hits that remain are operations' names.
- **The agent kit** changes after: `tool-bindings` (ids snake_case and permanent from the first release, from the label; the White Balance id), `port-module` (a port's spec lists its actions with ids from the labels), `new-plugin` and `ui-conventions` where they name a tool's id.
