# The tools' words in British English, the source language (docs/gui.md, Tool panels
# from definitions). Each id follows from the tool's definition in apertrust-tools:
#   tool-<tool>-title, tool-<tool>-description, tool-<tool>-enable but an always-on tool's,
#   the name of its action turning it on or off, its title by reference so that American
#   English spells it its way, tool-<tool>-auto, tool-<tool>-tab-<tab>,
#   tool-<tool>-group-<group>, tool-<tool>-collapsible-<group>,
#   tool-<tool>-control-<control>-label, -full and -promise,
#   tool-<tool>-control-<control>-label-value where the tool gives a value of the
#   photo's after the label, tool-<tool>-control-<control>-option-<option>, with
#   -option-<option>-unavailable for a segmented choice's option a photo does not list,
#   tool-<tool>-control-<control>-unavailable for what a disabled control's tooltip says
#   in place of its promise, where the tool gives one,
#   a tool's setting's
#   tool-<tool>-setting-<setting>-label, -full, -promise and -option-<option>, and a
#   preset row's tool-<tool>-preset-<preset>-label, -full, -promise and
#   -option-<option>.
# Each title has a .search attribute, the other words Find Tool… finds the tool by (decision
# 96): darktable's name for its module and darktable's aliases for it, as darktable's
# strings and translations write them at the reference release, | between them; a
# utility's is on its section-<id> in ui.ftl. American English writes it again where it
# respells the title.
# Units are unit-<unit>, and a preset row's Custom preset-custom, in ui.ftl. A test in
# crates/tools/tests checks that every id a built-in tool implies is here; Ukrainian
# (uk) and Polish (pl) translate each one.

## Raw black/white point (docs/tools/raw-black-white-point.md): darktable's raw
## black/white point, its labels and tooltips in British English.

tool-raw_black_white_point-title = Raw Black/White Point
    .search = raw black/white point
tool-raw_black_white_point-description = Sets where black and white lie in the camera’s raw data, as the sensor recorded them. Usually left as it is: change it only with great care.
tool-raw_black_white_point-control-black_level_0-label = Black level 0
tool-raw_black_white_point-control-black_level_0-full = Black level 0
tool-raw_black_white_point-control-black_level_0-promise = Black level 0.
tool-raw_black_white_point-control-black_level_1-label = Black level 1
tool-raw_black_white_point-control-black_level_1-full = Black level 1
tool-raw_black_white_point-control-black_level_1-promise = Black level 1.
tool-raw_black_white_point-control-black_level_2-label = Black level 2
tool-raw_black_white_point-control-black_level_2-full = Black level 2
tool-raw_black_white_point-control-black_level_2-promise = Black level 2.
tool-raw_black_white_point-control-black_level_3-label = Black level 3
tool-raw_black_white_point-control-black_level_3-full = Black level 3
tool-raw_black_white_point-control-black_level_3-promise = Black level 3.
tool-raw_black_white_point-control-white_point-label = White point
tool-raw_black_white_point-control-white_point-full = White point
tool-raw_black_white_point-control-white_point-promise = White point.
tool-raw_black_white_point-control-flat_field_correction-label = Flat field correction
tool-raw_black_white_point-control-flat_field_correction-full = Flat field correction
tool-raw_black_white_point-control-flat_field_correction-promise = Raw flat field correction to compensate for lens shading.
tool-raw_black_white_point-control-flat_field_correction-option-disabled = Disabled
tool-raw_black_white_point-control-flat_field_correction-option-embedded_gainmap = Embedded GainMap

## Highlight reconstruction (docs/tools/highlight-reconstruction.md): darktable's
## highlight reconstruction, its labels and tooltips in British English.

tool-highlight_reconstruction-title = Highlight Reconstruction
    .search = highlight reconstruction
tool-highlight_reconstruction-description = Keeps clipped highlights from turning magenta and tries to recover their colour. Reach for it when the brightest areas look flat or tinted.
tool-highlight_reconstruction-enable = Turn { tool-highlight_reconstruction-title } on or off
tool-highlight_reconstruction-control-method-label = Method
tool-highlight_reconstruction-control-method-full = Method
tool-highlight_reconstruction-control-method-promise = Highlight reconstruction method.
tool-highlight_reconstruction-control-method-option-inpaint_opposed = Inpaint opposed
tool-highlight_reconstruction-control-method-option-reconstruct_in_lch = Reconstruct in LCh
tool-highlight_reconstruction-control-method-option-clip_highlights = Clip highlights
tool-highlight_reconstruction-control-method-option-segmentation_based = Segmentation based
tool-highlight_reconstruction-control-method-option-guided_laplacians = Guided laplacians
tool-highlight_reconstruction-control-clipping_threshold-label = Clipping threshold
tool-highlight_reconstruction-control-clipping_threshold-full = Clipping threshold
tool-highlight_reconstruction-control-clipping_threshold-promise = Manually adjust the clipping threshold mostly used against magenta highlights. You might use this for tuning 'Laplacian', 'Inpaint opposed' or 'Segmentation' modes, especially if camera white point is incorrect.
tool-highlight_reconstruction-control-combine-label = Combine
tool-highlight_reconstruction-control-combine-full = Combine
tool-highlight_reconstruction-control-combine-promise = Combine closely related clipped segments by morphological operations. This often leads to improved colour reconstruction for tiny segments before dark background.
tool-highlight_reconstruction-control-candidating-label = Candidating
tool-highlight_reconstruction-control-candidating-full = Candidating
tool-highlight_reconstruction-control-candidating-promise = Select inpainting after segmentation analysis. Increase to favour candidates found in segmentation analysis, decrease for opposed means inpainting.
tool-highlight_reconstruction-control-rebuild-label = Rebuild
tool-highlight_reconstruction-control-rebuild-full = Rebuild
tool-highlight_reconstruction-control-rebuild-promise = Approximate lost data in regions with all photosites clipped, the effect depends on segment size and border gradients. Choose a mode tuned for segment size or the generic mode that tries to find best settings for every segment. Small means areas with a diameter less than 25 pixels, large is best for greater than 100. The flat modes ignore narrow unclipped structures (like power lines) to keep highlights rebuilt and avoid gradients.
tool-highlight_reconstruction-control-rebuild-option-off = Off
tool-highlight_reconstruction-control-rebuild-option-generic = Generic
tool-highlight_reconstruction-control-rebuild-option-flat_generic = Flat generic
tool-highlight_reconstruction-control-rebuild-option-small_segments = Small segments
tool-highlight_reconstruction-control-rebuild-option-large_segments = Large segments
tool-highlight_reconstruction-control-rebuild-option-flat_small_segments = Flat small segments
tool-highlight_reconstruction-control-rebuild-option-flat_large_segments = Flat large segments
tool-highlight_reconstruction-control-strength-label = Strength
tool-highlight_reconstruction-control-strength-full = Strength
tool-highlight_reconstruction-control-strength-promise = Set strength of rebuilding in regions with all photosites clipped.
tool-highlight_reconstruction-control-noise_level-label = Noise level
tool-highlight_reconstruction-control-noise_level-full = Noise level
tool-highlight_reconstruction-control-noise_level-promise = Add noise to visually blend the reconstructed areas into the rest of the noisy image. Useful at high ISO.
tool-highlight_reconstruction-control-iterations-label = Iterations
tool-highlight_reconstruction-control-iterations-full = Iterations
tool-highlight_reconstruction-control-iterations-promise = Increase if magenta highlights don't get fully corrected. Each new iteration brings a performance penalty.
tool-highlight_reconstruction-control-inpaint_flat_colour-label = Inpaint a flat colour
tool-highlight_reconstruction-control-inpaint_flat_colour-full = Inpaint a flat colour
tool-highlight_reconstruction-control-inpaint_flat_colour-promise = Increase if magenta highlights don't get fully corrected. This may produce non-smooth boundaries between valid and clipped regions.
tool-highlight_reconstruction-control-diameter_of_reconstruction-label = Diameter of reconstruction
tool-highlight_reconstruction-control-diameter_of_reconstruction-full = Diameter of reconstruction
tool-highlight_reconstruction-control-diameter_of_reconstruction-promise = Increase to correct larger clipped areas. Large values bring huge performance penalties.
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_2 = 2 px
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_4 = 4 px
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_8 = 8 px
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_16 = 16 px
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_32 = 32 px
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_64 = 64 px
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_128 = 128 px (slow)
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_256 = 256 px (slow)
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_512 = 512 px (very slow)
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_1024 = 1024 px (very slow)
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_2048 = 2048 px (insanely slow)
tool-highlight_reconstruction-control-diameter_of_reconstruction-option-px_4096 = 4096 px (insanely slow)

## Demosaic (docs/tools/demosaic.md): darktable's demosaic, its labels and tooltips in
## British English, the method's two tooltips, for Bayer and X-Trans sensors, in one.

tool-demosaic-title = Demosaic
    .search = demosaic
tool-demosaic-description = Turns the sensor’s mosaic of red, green and blue into full-colour pixels. Usually left as it is: change it when fine detail shows mazes or false colour.
tool-demosaic-control-method-label = Method
tool-demosaic-control-method-full = Demosaicing method
tool-demosaic-control-method-promise = Demosaicing method. For a Bayer sensor PPG and RCD are fast, AMaZE and LMMSE are slow; LMMSE is suited best for high ISO images; VNG4 is good in rare cases avoiding maze patterns. For an X-Trans sensor Markesteijn 3-pass and frequency domain chroma are slow. Dual demosaicers increase processing time by blending a VNG variant in a second pass.
tool-demosaic-control-method-option-ppg = PPG
tool-demosaic-control-method-option-amaze = AMaZE
tool-demosaic-control-method-option-vng4 = VNG4
tool-demosaic-control-method-option-rcd = RCD
tool-demosaic-control-method-option-lmmse = LMMSE
tool-demosaic-control-method-option-rcd_dual = RCD (dual)
tool-demosaic-control-method-option-amaze_dual = AMaZE (dual)
tool-demosaic-control-method-option-passthrough = Passthrough (monochrome)
tool-demosaic-control-method-option-photosite_colour = Photosite colour (debug)
tool-demosaic-control-method-option-vng = VNG
tool-demosaic-control-method-option-markesteijn_1_pass = Markesteijn 1-pass
tool-demosaic-control-method-option-markesteijn_3_pass = Markesteijn 3-pass
tool-demosaic-control-method-option-frequency_domain_chroma = Frequency domain chroma
tool-demosaic-control-method-option-markesteijn_3_pass_dual = Markesteijn 3-pass (dual)
tool-demosaic-control-method-option-passthrough_x_trans = Passthrough (monochrome)
tool-demosaic-control-method-option-photosite_colour_x_trans = Photosite colour (debug)
tool-demosaic-control-method-option-monochrome = Monochrome
tool-demosaic-control-dual_threshold-label = Dual threshold
tool-demosaic-control-dual_threshold-full = Dual threshold
tool-demosaic-control-dual_threshold-promise = Contrast threshold for dual demosaic: 0.0 for high frequency content, 1.0 for flat content.
tool-demosaic-control-edge_threshold-label = Edge threshold
tool-demosaic-control-edge_threshold-full = Edge threshold
tool-demosaic-control-edge_threshold-promise = Threshold for edge-aware median: 0.0 switches it off, 1.0 ignores edges.
tool-demosaic-control-lmmse_refine-label = LMMSE refine
tool-demosaic-control-lmmse_refine-full = LMMSE refine
tool-demosaic-control-lmmse_refine-promise = LMMSE refinement steps. The median steps average the output; refine adds some recalculation of red and blue channels.
tool-demosaic-control-lmmse_refine-option-basic = Basic
tool-demosaic-control-lmmse_refine-option-median = Median
tool-demosaic-control-lmmse_refine-option-median_3x = 3x median
tool-demosaic-control-lmmse_refine-option-refine_and_medians = Refine & medians
tool-demosaic-control-lmmse_refine-option-refine_2x_and_medians = 2x refine + medians
tool-demosaic-control-colour_smoothing-label = Colour smoothing
tool-demosaic-control-colour_smoothing-full = Colour smoothing
tool-demosaic-control-colour_smoothing-promise = How many colour smoothing median steps after demosaicing.
tool-demosaic-control-colour_smoothing-option-disabled = Disabled
tool-demosaic-control-colour_smoothing-option-once = Once
tool-demosaic-control-colour_smoothing-option-twice = Twice
tool-demosaic-control-colour_smoothing-option-three_times = Three times
tool-demosaic-control-colour_smoothing-option-four_times = Four times
tool-demosaic-control-colour_smoothing-option-five_times = Five times
tool-demosaic-control-match_greens-label = Match greens
tool-demosaic-control-match_greens-full = Match greens
tool-demosaic-control-match_greens-promise = Green channels matching method. Only applies for some old sensors.
tool-demosaic-control-match_greens-option-disabled = Disabled
tool-demosaic-control-match_greens-option-local_average = Local average
tool-demosaic-control-match_greens-option-full_average = Full average
tool-demosaic-control-match_greens-option-full_and_local_average = Full and local average
tool-demosaic-control-capture_sharpen-label = Capture sharpen
tool-demosaic-control-capture_sharpen-full = Capture sharpen
tool-demosaic-control-capture_sharpen-promise = Capture sharpen recovers details lost due to in-camera blurring, which can be caused by diffraction, the anti-aliasing filter or other sources of Gaussian-type blur.
tool-demosaic-collapsible-capture_sharpen_controls = Capture sharpen controls
tool-demosaic-control-iterations-label = Iterations
tool-demosaic-control-iterations-full = Capture sharpen iterations
tool-demosaic-control-iterations-promise = Set effect strength by iterations.
tool-demosaic-control-radius-label = Radius
tool-demosaic-control-radius-full = Capture sharpen radius
tool-demosaic-control-radius-promise = Capture sharpen radius should reflect the overall Gaussian-type blur of the camera sensor, possibly the anti-aliasing filter and the lens. Increasing this too far will soon lead to artefacts like halos and ringing, especially when used with a large iterations setting. A radius set to zero will be recalculated automatically the next run; use for presets.
tool-demosaic-control-contrast_sensitivity-label = Contrast sensitivity
tool-demosaic-control-contrast_sensitivity-full = Capture sharpen contrast sensitivity
tool-demosaic-control-contrast_sensitivity-promise = Restrict capture sharpening to areas with high local contrast: increase to exclude flat areas in very dark or noisy images, decrease for well exposed and low noise images. A threshold set to zero will be reset to defaults the next run; use for presets.
tool-demosaic-control-corner_boost-label = Corner boost
tool-demosaic-control-corner_boost-full = Capture sharpen corner boost
tool-demosaic-control-corner_boost-promise = Further increase sharpen radius at image corners; the sharp centre of the image will not be affected.
tool-demosaic-control-sharp_centre-label = Sharp centre
tool-demosaic-control-sharp_centre-full = Capture sharpen sharp centre
tool-demosaic-control-sharp_centre-promise = Adjust to the sharp image centre.

## Dynamic range (decision 142), its method AgX (docs/tools/agx.md): AgX's page of Apertrust's own,
## Tones and Colours (decision 141), its labels and tooltips in British English. A tooltip gives the
## effect first, then darktable's word. A full name says which group a short label is in, as
## darktable's shortcuts do.

tool-dynamic_range-title = Dynamic Range
    .search = AgX|sigmoid|filmic|tone mapping|tone mapper|view transform|display transform|profile|look|film|highlight recovery
tool-dynamic_range-description = The photo’s base rendering: fits the scene’s light into what a screen or a print can show, with natural highlights and colours. Its methods are tone mappers: Sigmoid, the simplest, and AgX, inspired by Blender’s.
tool-dynamic_range-auto_adjust = Fit the White point and Black point to the photo
tool-dynamic_range-auto_adjust-method = Only AgX can fit itself to the photo
tool-dynamic_range-enable = Turn { tool-dynamic_range-title } on or off
tool-dynamic_range-control-method-label = Method
tool-dynamic_range-control-method-full = Method
tool-dynamic_range-control-method-promise = How the scene’s light becomes the picture, each method with its own curve
tool-dynamic_range-control-method-option-sigmoid = Sigmoid
tool-dynamic_range-control-method-option-sigmoid-promise = Sigmoid: one smooth curve set by its contrast, the simplest (darktable: sigmoid)
tool-dynamic_range-control-method-option-agx = AgX
tool-dynamic_range-control-method-option-agx-promise = AgX: natural highlights and colours, the default (darktable: agx)
# The tabs, Tones and Colours for each method, so a switch of method reads the same.
tool-dynamic_range-tab-agx_tones = Tones
tool-dynamic_range-tab-agx_tones-promise = How the curve spreads the photo’s light: the fit, contrast, white and black points, roll-offs, look and the curve’s shape (darktable: settings)
tool-dynamic_range-tab-agx_colours = Colours
tool-dynamic_range-tab-agx_colours-promise = How bright colours are handled: the colour style and each colour’s fade and hue shift before and after the curve (darktable: primaries)
tool-dynamic_range-tab-sigmoid_tones = Tones
tool-dynamic_range-tab-sigmoid_tones-promise = How the curve spreads the photo’s light: its contrast, its balance and the display’s white and black (darktable: contrast, skew, display luminance)
tool-dynamic_range-tab-sigmoid_colours = Colours
tool-dynamic_range-tab-sigmoid_colours-promise = How bright colours are handled: faded to white or kept, and each colour’s fade and hue shift (darktable: color processing, preserve hue, primaries)
tool-dynamic_range-collapsible-agx_look = Look
tool-dynamic_range-collapsible-agx_curve = Curve
tool-dynamic_range-group-agx_before_curve = Before the curve
tool-dynamic_range-group-agx_after_curve = After the curve
# Fit to photo's line: darktable's auto tune levels, its picker setting both points.
tool-dynamic_range-group-agx_fit_to_photo = Fit to photo
tool-dynamic_range-picker-agx_fit_to_photo-label = Fit to photo
tool-dynamic_range-picker-agx_fit_to_photo-full = Fit to photo: pick from the photo
tool-dynamic_range-picker-agx_fit_to_photo-promise = Sets White point and Black point from the selected area (darktable: auto tune levels).
# Match Exposure, in the tool's options: darktable's read exposure.
tool-dynamic_range-action-agx_match_exposure-label = Match Exposure
tool-dynamic_range-action-agx_match_exposure-full = Match Exposure
tool-dynamic_range-action-agx_match_exposure-promise = Sets White point and Black point from the Exposure tool, for a photo whose Exposure changed after the range was set (darktable: read exposure).
# The pickers on the quads.
tool-dynamic_range-picker-agx_white_point-full = White point: pick from the photo
tool-dynamic_range-picker-agx_white_point-promise = Picks the white point from the selected area.
tool-dynamic_range-picker-agx_black_point-full = Black point: pick from the photo
tool-dynamic_range-picker-agx_black_point-promise = Picks the black point from the selected area.
tool-dynamic_range-picker-agx_subject_exposure-full = Subject exposure: pick from the photo
tool-dynamic_range-picker-agx_subject_exposure-promise = Sets the subject’s exposure from the average luminance of the selected area.
tool-dynamic_range-picker-agx_subject_brightness-full = Subject brightness: pick from the photo
tool-dynamic_range-picker-agx_subject_brightness-promise = Sets the subject’s exposure from the average luminance of the selected area, and Subject brightness to what the curve before the pick gives at that exposure.
tool-dynamic_range-control-agx_white_point-label = White point
tool-dynamic_range-control-agx_white_point-full = White point
tool-dynamic_range-control-agx_white_point-promise = How far above mid-grey the white point is, in EV: lighter than this is clipped to white (darktable: white relative exposure).
tool-dynamic_range-control-agx_black_point-label = Black point
tool-dynamic_range-control-agx_black_point-full = Black point
tool-dynamic_range-control-agx_black_point-promise = How far below mid-grey the black point is, in EV: darker than this is clipped to black (darktable: black relative exposure).
tool-dynamic_range-control-agx_contrast-label = Contrast
tool-dynamic_range-control-agx_contrast-full = Curve contrast
tool-dynamic_range-control-agx_contrast-promise = How steep the curve is around the subject: higher is punchier mid-tones.
tool-dynamic_range-control-agx_highlight_roll_off-label = Highlight roll-off
tool-dynamic_range-control-agx_highlight_roll_off-full = Highlight roll-off
tool-dynamic_range-control-agx_highlight_roll_off-promise = How the highlights ease into white. Higher values keep the slope nearly constant for longer, at the cost of a more sudden drop near white (darktable: shoulder power).
tool-dynamic_range-control-agx_shadow_roll_off-label = Shadow roll-off
tool-dynamic_range-control-agx_shadow_roll_off-full = Shadow roll-off
tool-dynamic_range-control-agx_shadow_roll_off-promise = How the shadows ease into black. Higher values keep the slope nearly constant for longer, at the cost of a more sudden drop near black (darktable: toe power).
tool-dynamic_range-warning-agx_highlight_roll_off =
    Highlight roll-off cannot be applied because the curve has lost its S shape
    due to the current settings for White point, Contrast and Subject brightness.
    To re-enable it, do one of the following:
    – increase Contrast
    – increase Subject brightness
    – increase White point
    – increase Curve gamma (in Curve)
tool-dynamic_range-warning-agx_shadow_roll_off =
    Shadow roll-off cannot be applied because the curve has lost its S shape
    due to the current settings for Black point, Contrast and Subject brightness.
    To re-enable it, do one of the following:
    – increase Contrast
    – decrease Subject brightness
    – decrease Black point (make it more negative)
    – decrease Curve gamma (in Curve)
tool-dynamic_range-control-agx_gain-label = Gain
tool-dynamic_range-control-agx_gain-full = Look gain
tool-dynamic_range-control-agx_gain-promise = Brightens or darkens, and changes contrast, after the curve. Exposure is the first place to brighten (darktable: look slope).
tool-dynamic_range-control-agx_shadow_lift-label = Shadow lift
tool-dynamic_range-control-agx_shadow_lift-full = Look shadow lift
tool-dynamic_range-control-agx_shadow_lift-promise = Deepens or lifts the shadows after the curve. Exposure is the first place to brighten (darktable: look lift).
tool-dynamic_range-control-agx_brightness-label = Brightness
tool-dynamic_range-control-agx_brightness-full = Look brightness
tool-dynamic_range-control-agx_brightness-promise = Increases or decreases brightness after the curve. Exposure is the first place to brighten (darktable: look brightness).
tool-dynamic_range-control-agx_subject_exposure-label = Subject exposure
tool-dynamic_range-control-agx_subject_exposure-full = Subject exposure
tool-dynamic_range-control-agx_subject_exposure-promise = Where the subject sits, in EV from mid-grey: the curve turns around it (darktable: pivot relative exposure).
tool-dynamic_range-control-agx_subject_brightness-label = Subject brightness
tool-dynamic_range-control-agx_subject_brightness-full = Subject brightness
tool-dynamic_range-control-agx_subject_brightness-promise = How bright the subject comes out, as a share of white: darkens or brightens it (darktable: pivot target output).
tool-dynamic_range-control-agx_highlights_start-label = Highlights start
tool-dynamic_range-control-agx_highlights_start-full = Highlights start
tool-dynamic_range-control-agx_highlights_start-promise = Where the curve starts to bend into the highlights: the length it stays straight above the subject. May clip highlights (darktable: shoulder start).
tool-dynamic_range-control-agx_shadows_start-label = Shadows start
tool-dynamic_range-control-agx_shadows_start-full = Shadows start
tool-dynamic_range-control-agx_shadows_start-promise = Where the curve starts to bend into the shadows: the length it stays straight below the subject. May crush shadows (darktable: toe start).
tool-dynamic_range-control-agx_output_white-label = Output white
tool-dynamic_range-control-agx_output_white-full = Output white
tool-dynamic_range-control-agx_output_white-promise = The brightest the curve goes, as a share of white (darktable: target white).
tool-dynamic_range-control-agx_output_black-label = Output black
tool-dynamic_range-control-agx_output_black-full = Output black
tool-dynamic_range-control-agx_output_black-promise = The darkest the curve goes, as a share of white. Raise for a faded look (darktable: target black).
tool-dynamic_range-control-agx_keep_s_shape-label = Keep S-shape
tool-dynamic_range-control-agx_keep_s_shape-full = Keep S-shape
tool-dynamic_range-control-agx_keep_s_shape-promise = Adjusts Curve gamma automatically, trying to make sure the curve always remains S-shaped (given that Contrast is high enough), so the roll-offs remain effective (darktable: keep the pivot on the diagonal).
tool-dynamic_range-control-agx_curve_gamma-label = Curve gamma
tool-dynamic_range-control-agx_curve_gamma-full = Curve gamma
tool-dynamic_range-control-agx_curve_gamma-promise = Shifts the representation (but not the output power) of the subject along the curve’s vertical axis. Immediate contrast around the subject is not affected, but shadows and highlights are; you may have to counteract it with Contrast or the roll-offs (darktable: curve y gamma).
tool-dynamic_range-control-agx_fit_margin-label = Fit margin
tool-dynamic_range-control-agx_fit_margin-full = Fit margin
tool-dynamic_range-control-agx_fit_margin-promise = Widens or narrows the range that Fit to photo, the pickers and Match Exposure compute, as a safety margin for extreme light; moving it changes nothing by itself (darktable: dynamic range scaling).
tool-dynamic_range-control-agx_saturation-label = Saturation
tool-dynamic_range-control-agx_saturation-full = Look saturation
tool-dynamic_range-control-agx_saturation-promise = Decreases or increases saturation.
tool-dynamic_range-control-agx_keep_hues-label = Keep hues
tool-dynamic_range-control-agx_keep_hues-full = Keep hues
tool-dynamic_range-control-agx_keep_hues-promise = Increase to bring hues closer to the original (darktable: preserve hue).
tool-dynamic_range-control-agx_colour_adjustments-label = Colour adjustments
tool-dynamic_range-control-agx_colour_adjustments-full = Colour adjustments
tool-dynamic_range-control-agx_colour_adjustments-promise = On applies the fades, restores and hue shifts below, which are at the heart of AgX; off leaves them out, keeping the curve, Look and Saturation. Without them the results are almost always worse, especially with bright, saturated lights (e.g. LEDs); off is mainly for experimenting (darktable: disable adjustments, shown the other way round).
tool-dynamic_range-preset-agx_colour_style-label = Colour style
tool-dynamic_range-preset-agx_colour_style-full = Colour style
tool-dynamic_range-preset-agx_colour_style-promise = Sets the primaries to one starting point; the row says Custom once you change any of them. Saturation, Keep hues and the curve stay as they are (darktable: Reset primaries).
tool-dynamic_range-preset-agx_colour_style-option-blender_like = Blender-like
tool-dynamic_range-preset-agx_colour_style-option-smooth = Smooth
tool-dynamic_range-preset-agx_colour_style-option-unmodified = Unmodified
tool-dynamic_range-preset-agx_colour_style-option-blender_like-promise = The primaries of Blender’s AgX, the ones the tool starts from (darktable: Reset primaries, blender-like).
tool-dynamic_range-preset-agx_colour_style-option-smooth-promise = Sigmoid’s smooth primaries, their purity not restored (darktable: Reset primaries, smooth).
tool-dynamic_range-preset-agx_colour_style-option-unmodified-promise = Rec. 2020’s primaries as they are, with no fade, hue shift or restore (darktable: Reset primaries, unmodified).
tool-dynamic_range-control-agx_red_fade-label = Red fade
tool-dynamic_range-control-agx_red_fade-full = Red fade
tool-dynamic_range-control-agx_red_fade-promise = Increase to desaturate reds in highlights faster (darktable: red attenuation).
tool-dynamic_range-control-agx_red_hue_shift-label = Red hue shift
tool-dynamic_range-control-agx_red_hue_shift-full = Red hue shift
tool-dynamic_range-control-agx_red_hue_shift-promise = Shifts the red primary towards yellow (+) or magenta (−) (darktable: red rotation).
tool-dynamic_range-control-agx_green_fade-label = Green fade
tool-dynamic_range-control-agx_green_fade-full = Green fade
tool-dynamic_range-control-agx_green_fade-promise = Increase to desaturate greens in highlights faster (darktable: green attenuation).
tool-dynamic_range-control-agx_green_hue_shift-label = Green hue shift
tool-dynamic_range-control-agx_green_hue_shift-full = Green hue shift
tool-dynamic_range-control-agx_green_hue_shift-promise = Shifts the green primary towards cyan (+) or yellow (−) (darktable: green rotation).
tool-dynamic_range-control-agx_blue_fade-label = Blue fade
tool-dynamic_range-control-agx_blue_fade-full = Blue fade
tool-dynamic_range-control-agx_blue_fade-promise = Increase to desaturate blues in highlights faster (darktable: blue attenuation).
tool-dynamic_range-control-agx_blue_hue_shift-label = Blue hue shift
tool-dynamic_range-control-agx_blue_hue_shift-full = Blue hue shift
tool-dynamic_range-control-agx_blue_hue_shift-promise = Shifts the blue primary towards magenta (+) or cyan (−) (darktable: blue rotation).
tool-dynamic_range-control-agx_reverse_all-label = Reverse all
tool-dynamic_range-control-agx_reverse_all-full = Reverse all
tool-dynamic_range-control-agx_reverse_all-promise = Completely restores purity, undoes all hue shifts, and hides the controls below. Uncheck to restore the previous state.
tool-dynamic_range-action-agx_copy_from_before-label = Copy from before
tool-dynamic_range-action-agx_copy_from_before-full = Copy from before
tool-dynamic_range-action-agx_copy_from_before-promise = Sets the restores and hue backs to undo the fades and hue shifts before the curve, but allows further editing (darktable: set from above).
tool-dynamic_range-control-agx_restore_all-label = Restore all
tool-dynamic_range-control-agx_restore_all-full = Restore all
tool-dynamic_range-control-agx_restore_all-promise = Overall restore of purity (darktable: master purity boost).
tool-dynamic_range-control-agx_hue_back_all-label = Hue back all
tool-dynamic_range-control-agx_hue_back_all-full = Hue back all
tool-dynamic_range-control-agx_hue_back_all-promise = Overall ratio of the hue shifts undone (darktable: master rotation reversal).
tool-dynamic_range-control-agx_red_restore-label = Red restore
tool-dynamic_range-control-agx_red_restore-full = Red restore
tool-dynamic_range-control-agx_red_restore-promise = Restores the purity of red, mostly in mid-tones and shadows (darktable: red purity boost).
tool-dynamic_range-control-agx_red_hue_back-label = Red hue back
tool-dynamic_range-control-agx_red_hue_back-full = Red hue back
tool-dynamic_range-control-agx_red_hue_back-promise = Reverses the colour shift in reds (darktable: red reverse rotation).
tool-dynamic_range-control-agx_green_restore-label = Green restore
tool-dynamic_range-control-agx_green_restore-full = Green restore
tool-dynamic_range-control-agx_green_restore-promise = Restores the purity of green, mostly in mid-tones and shadows (darktable: green purity boost).
tool-dynamic_range-control-agx_green_hue_back-label = Green hue back
tool-dynamic_range-control-agx_green_hue_back-full = Green hue back
tool-dynamic_range-control-agx_green_hue_back-promise = Reverses the colour shift in greens (darktable: green reverse rotation).
tool-dynamic_range-control-agx_blue_restore-label = Blue restore
tool-dynamic_range-control-agx_blue_restore-full = Blue restore
tool-dynamic_range-control-agx_blue_restore-promise = Restores the purity of blue, mostly in mid-tones and shadows (darktable: blue purity boost).
tool-dynamic_range-control-agx_blue_hue_back-label = Blue hue back
tool-dynamic_range-control-agx_blue_hue_back-full = Blue hue back
tool-dynamic_range-control-agx_blue_hue_back-promise = Reverses the colour shift in blues (darktable: blue reverse rotation).
tool-dynamic_range-control-agx_base_primaries-label = Base primaries
tool-dynamic_range-control-agx_base_primaries-full = Base primaries
tool-dynamic_range-control-agx_base_primaries-promise = Colour space primaries to use as the base for the adjustments below. Export profile uses the profile set in Output Colour Profile.
tool-dynamic_range-control-agx_base_primaries-option-export_profile = Export profile
tool-dynamic_range-control-agx_base_primaries-option-working_profile = Working profile
tool-dynamic_range-control-agx_base_primaries-option-rec2020 = Rec2020
tool-dynamic_range-control-agx_base_primaries-option-display_p3 = Display P3
tool-dynamic_range-control-agx_base_primaries-option-adobe_rgb = Adobe RGB (compatible)
tool-dynamic_range-control-agx_base_primaries-option-srgb = sRGB

# The Sigmoid method (decision 146, docs/tools/sigmoid.md): two tabs, its words AgX's
# wherever the two mean the same, darktable's word in each tooltip.
tool-dynamic_range-collapsible-sigmoid_output = Output
tool-dynamic_range-control-sigmoid_contrast-label = Contrast
tool-dynamic_range-control-sigmoid_contrast-full = Contrast
tool-dynamic_range-control-sigmoid_contrast-promise = The curve’s slope around middle grey; higher brings the highlights and shadows in sooner (darktable: contrast).
tool-dynamic_range-control-sigmoid_contrast_balance-label = Contrast balance
tool-dynamic_range-control-sigmoid_contrast_balance-full = Contrast balance
tool-dynamic_range-control-sigmoid_contrast_balance-promise = Moves the contrast towards the highlights (+) or the shadows (−); the other end gets softer (darktable: skew).
tool-dynamic_range-control-sigmoid_bright_colours-label = Bright colours
tool-dynamic_range-control-sigmoid_bright_colours-full = Bright colours
tool-dynamic_range-control-sigmoid_bright_colours-promise = How the brightest colours reach white: Fade to white lets them pale as they brighten, each channel on its own curve; Keep colour keeps their colour, the curve on their brightness (darktable: color processing, per channel or RGB ratio).
tool-dynamic_range-control-sigmoid_bright_colours-option-fade_to_white = Fade to white
tool-dynamic_range-control-sigmoid_bright_colours-option-keep_colour = Keep colour
tool-dynamic_range-control-sigmoid_keep_hues-label = Keep hues
tool-dynamic_range-control-sigmoid_keep_hues-full = Keep hues
tool-dynamic_range-control-sigmoid_keep_hues-promise = Increase to bring hues closer to the original where Fade to white twists them (darktable: preserve hue).
tool-dynamic_range-control-sigmoid_red_fade-label = Red fade
tool-dynamic_range-control-sigmoid_red_fade-full = Red fade
tool-dynamic_range-control-sigmoid_red_fade-promise = Increase to desaturate reds in highlights faster (darktable: red attenuation).
tool-dynamic_range-control-sigmoid_red_hue_shift-label = Red hue shift
tool-dynamic_range-control-sigmoid_red_hue_shift-full = Red hue shift
tool-dynamic_range-control-sigmoid_red_hue_shift-promise = Shifts the red primary towards yellow (+) or magenta (−) (darktable: red rotation).
tool-dynamic_range-control-sigmoid_green_fade-label = Green fade
tool-dynamic_range-control-sigmoid_green_fade-full = Green fade
tool-dynamic_range-control-sigmoid_green_fade-promise = Increase to desaturate greens in highlights faster (darktable: green attenuation).
tool-dynamic_range-control-sigmoid_green_hue_shift-label = Green hue shift
tool-dynamic_range-control-sigmoid_green_hue_shift-full = Green hue shift
tool-dynamic_range-control-sigmoid_green_hue_shift-promise = Shifts the green primary towards cyan (+) or yellow (−) (darktable: green rotation).
tool-dynamic_range-control-sigmoid_blue_fade-label = Blue fade
tool-dynamic_range-control-sigmoid_blue_fade-full = Blue fade
tool-dynamic_range-control-sigmoid_blue_fade-promise = Increase to desaturate blues in highlights faster (darktable: blue attenuation).
tool-dynamic_range-control-sigmoid_blue_hue_shift-label = Blue hue shift
tool-dynamic_range-control-sigmoid_blue_hue_shift-full = Blue hue shift
tool-dynamic_range-control-sigmoid_blue_hue_shift-promise = Shifts the blue primary towards magenta (+) or cyan (−) (darktable: blue rotation).
tool-dynamic_range-control-sigmoid_restore-label = Restore
tool-dynamic_range-control-sigmoid_restore-full = Restore
tool-dynamic_range-control-sigmoid_restore-promise = Brings back some of the purity the fades took, after the curve (darktable: recover purity).
tool-dynamic_range-control-sigmoid_base_primaries-label = Base primaries
tool-dynamic_range-control-sigmoid_base_primaries-full = Base primaries
tool-dynamic_range-control-sigmoid_base_primaries-promise = Colour space primaries to use as the base for the adjustments above. Working profile uses the profile set in Input Colour Profile (darktable: base primaries).
tool-dynamic_range-control-sigmoid_base_primaries-option-working_profile = Working profile
tool-dynamic_range-control-sigmoid_base_primaries-option-rec2020 = Rec2020
tool-dynamic_range-control-sigmoid_base_primaries-option-display_p3 = Display P3
tool-dynamic_range-control-sigmoid_base_primaries-option-adobe_rgb = Adobe RGB (compatible)
tool-dynamic_range-control-sigmoid_base_primaries-option-srgb = sRGB
tool-dynamic_range-control-sigmoid_output_white-label = Output white
tool-dynamic_range-control-sigmoid_output_white-full = Output white
tool-dynamic_range-control-sigmoid_output_white-promise = The brightest the curve goes, as a share of the display’s white; above 100 % for an HDR display (darktable: target white).
tool-dynamic_range-control-sigmoid_output_black-label = Output black
tool-dynamic_range-control-sigmoid_output_black-full = Output black
tool-dynamic_range-control-sigmoid_output_black-promise = The darkest the curve goes, as a share of the display’s white. Raise for a faded look (darktable: target black).

## Input colour profile (docs/tools/input-colour-profile.md): darktable's input color
## profile, its labels and its profiles' names in British English. darktable's tooltips
## for the two profiles name the folders it loads ICC files from, which Apertrust does
## not read.

tool-input_colour_profile-title = Input Colour Profile
    .search = input color profile
tool-input_colour_profile-description = Takes the camera’s colours into the colour space every later tool works in. Usually left at the camera’s own matrix.
tool-input_colour_profile-control-input_profile-label = Input profile
tool-input_colour_profile-control-input_profile-full = Input profile
tool-input_colour_profile-control-input_profile-promise = The colour profile the camera's colours are read in.
tool-input_colour_profile-control-input_profile-option-embedded_matrix = Embedded matrix
tool-input_colour_profile-control-input_profile-option-standard_colour_matrix = Standard colour matrix
tool-input_colour_profile-control-input_profile-option-srgb = sRGB
tool-input_colour_profile-control-input_profile-option-adobe_rgb = Adobe RGB (compatible)
tool-input_colour_profile-control-input_profile-option-linear_rec709_rgb = Linear Rec709 RGB
tool-input_colour_profile-control-input_profile-option-rec709_rgb = Rec709 RGB
tool-input_colour_profile-control-input_profile-option-linear_rec2020_rgb = Linear Rec2020 RGB
tool-input_colour_profile-control-input_profile-option-pq_rec2020_rgb = PQ Rec2020 RGB
tool-input_colour_profile-control-input_profile-option-hlg_rec2020_rgb = HLG Rec2020 RGB
tool-input_colour_profile-control-input_profile-option-pq_p3_rgb = PQ P3 RGB
tool-input_colour_profile-control-input_profile-option-hlg_p3_rgb = HLG P3 RGB
tool-input_colour_profile-control-input_profile-option-display_p3_rgb = Display P3 RGB
tool-input_colour_profile-control-input_profile-option-linear_prophoto_rgb = Linear ProPhoto RGB
tool-input_colour_profile-control-input_profile-option-linear_xyz = Linear XYZ
tool-input_colour_profile-control-input_profile-option-lab = Lab
tool-input_colour_profile-control-input_profile-option-linear_infrared_bgr = Linear infrared BGR
tool-input_colour_profile-control-input_profile-option-brg = BRG (for testing)
tool-input_colour_profile-control-working_profile-label = Working profile
tool-input_colour_profile-control-working_profile-full = Working profile
tool-input_colour_profile-control-working_profile-promise = The colour space every tool after this one works in.
tool-input_colour_profile-control-working_profile-option-srgb = sRGB (web-safe)
tool-input_colour_profile-control-working_profile-option-adobe_rgb = Adobe RGB (compatible)
tool-input_colour_profile-control-working_profile-option-linear_rec709_rgb = Linear Rec709 RGB
tool-input_colour_profile-control-working_profile-option-rec709_rgb = Rec709 RGB
tool-input_colour_profile-control-working_profile-option-linear_rec2020_rgb = Linear Rec2020 RGB
tool-input_colour_profile-control-working_profile-option-pq_rec2020_rgb = PQ Rec2020 RGB
tool-input_colour_profile-control-working_profile-option-hlg_rec2020_rgb = HLG Rec2020 RGB
tool-input_colour_profile-control-working_profile-option-pq_p3_rgb = PQ P3 RGB
tool-input_colour_profile-control-working_profile-option-hlg_p3_rgb = HLG P3 RGB
tool-input_colour_profile-control-working_profile-option-display_p3_rgb = Display P3 RGB
tool-input_colour_profile-control-working_profile-option-linear_prophoto_rgb = Linear ProPhoto RGB
tool-input_colour_profile-control-gamut_clipping-label = Gamut clipping
tool-input_colour_profile-control-gamut_clipping-full = Gamut clipping
tool-input_colour_profile-control-gamut_clipping-promise = Confine Lab values to gamut of RGB colour space.
tool-input_colour_profile-control-gamut_clipping-option-off = Off
tool-input_colour_profile-control-gamut_clipping-option-srgb = sRGB
tool-input_colour_profile-control-gamut_clipping-option-adobe_rgb = Adobe RGB (compatible)
tool-input_colour_profile-control-gamut_clipping-option-linear_rec709_rgb = Linear Rec709 RGB
tool-input_colour_profile-control-gamut_clipping-option-linear_rec2020_rgb = Linear Rec2020 RGB

## Output colour profile (docs/tools/output-colour-profile.md): darktable's output color
## profile, its label and its profiles' names in British English. darktable's tooltip
## names the folders it loads ICC files from, which Apertrust does not read yet.

tool-output_colour_profile-title = Output Colour Profile
    .search = output color profile
tool-output_colour_profile-description = Converts the finished picture into the colours of the file you export. Usually left at sRGB, which suits screens and the web.
tool-output_colour_profile-control-export_profile-label = Export profile
tool-output_colour_profile-control-export_profile-full = Export profile
tool-output_colour_profile-control-export_profile-promise = The colour profile the image is exported in.
tool-output_colour_profile-control-export_profile-option-srgb = sRGB (web-safe)
tool-output_colour_profile-control-export_profile-option-adobe_rgb = Adobe RGB (compatible)
tool-output_colour_profile-control-export_profile-option-linear_rec709_rgb = Linear Rec709 RGB
tool-output_colour_profile-control-export_profile-option-rec709_rgb = Rec709 RGB
tool-output_colour_profile-control-export_profile-option-linear_rec2020_rgb = Linear Rec2020 RGB
tool-output_colour_profile-control-export_profile-option-pq_rec2020_rgb = PQ Rec2020 RGB
tool-output_colour_profile-control-export_profile-option-hlg_rec2020_rgb = HLG Rec2020 RGB
tool-output_colour_profile-control-export_profile-option-pq_p3_rgb = PQ P3 RGB
tool-output_colour_profile-control-export_profile-option-hlg_p3_rgb = HLG P3 RGB
tool-output_colour_profile-control-export_profile-option-display_p3_rgb = Display P3 RGB
tool-output_colour_profile-control-export_profile-option-linear_prophoto_rgb = Linear ProPhoto RGB
tool-output_colour_profile-control-export_profile-option-brg = BRG (for testing)

## White balance (docs/tools/white-balance.md): darktable's white balance, its labels
## and tooltips in British English.

tool-white_balance-title = White Balance
    .search = white balance
tool-white_balance-description = The colour of the light the photo was taken in, so white comes out white. Colour Calibration follows it unless you set the light there.
tool-white_balance-auto_adjust = Set the white balance from the photo
tool-white_balance-auto_adjust-no_neutral = No neutral area found in the photo; pick one with the picker
tool-white_balance-auto_adjust-too_large = No light measured: the photo is too large for the graphics card
tool-white_balance-enable = Turn { tool-white_balance-title } on or off
tool-white_balance-preset-light_presets-label = Light
tool-white_balance-preset-light_presets-full = Light
tool-white_balance-preset-light_presets-promise = The light the photo was taken in. Pick an area that should be neutral, or drag Temperature and Tint.
tool-white_balance-preset-light_presets-option-as_shot = As shot
tool-white_balance-preset-light_presets-option-picked_area = Pick an area…
tool-white_balance-preset-light_presets-option-custom = Custom
tool-white_balance-preset-light_presets-option-from_colour_calibration = From Colour Calibration
tool-white_balance-preset-light_presets-option-calibration_reference = Calibration reference
tool-white_balance-preset-light_presets-option-as_shot-promise = The camera's white balance for this photo. Pasted onto another photo, it uses that photo's own.
tool-white_balance-preset-light_presets-option-picked_area-promise = Drag over something that should be white or grey.
tool-white_balance-preset-light_presets-option-custom-promise = Your own balance; brings back your last values for this photo.
tool-white_balance-preset-light_presets-option-calibration_reference-promise = The camera's reference balance; set the light in Colour Calibration.
tool-white_balance-preset-light_presets-option-from_colour_calibration-promise = The light is set in Colour Calibration. To set it here again, choose From White Balance there.
tool-white_balance-preset-light_presets-listed-promise = The camera's own { $name } setting.
tool-white_balance-preset-light_presets-listed-daylight = Daylight
tool-white_balance-preset-light_presets-listed-cloudy = Cloudy
tool-white_balance-preset-light_presets-listed-tungsten = Tungsten
tool-white_balance-preset-light_presets-listed-fluorescent = Fluorescent
tool-white_balance-preset-light_presets-listed-fluorescent_high = Fluorescent high
tool-white_balance-preset-light_presets-listed-daylight_fluorescent = Daylight fluorescent
tool-white_balance-preset-light_presets-listed-underwater = Underwater
tool-white_balance-preset-light_presets-listed-flash = Flash
tool-white_balance-preset-light_presets-listed-shade = Shade
tool-white_balance-preset-light_presets-listed-cool_white_fluorescent = Cool white fluorescent
tool-white_balance-preset-light_presets-listed-white_fluorescent = White fluorescent
tool-white_balance-preset-light_presets-listed-kelvin_5000 = 5000 K
tool-white_balance-preset-light_presets-listed-kelvin_6500 = 6500 K
tool-white_balance-preset-light_presets-listed-warm_white_fluorescent = Warm white fluorescent
tool-white_balance-preset-light_presets-listed-incandescent = Incandescent
tool-white_balance-preset-light_presets-listed-day_white_fluorescent = Day white fluorescent
tool-white_balance-preset-light_presets-listed-kelvin_2700 = 2700 K
tool-white_balance-preset-light_presets-listed-kelvin_3000 = 3000 K
tool-white_balance-preset-light_presets-listed-kelvin_3300 = 3300 K
tool-white_balance-preset-light_presets-listed-kelvin_2500 = 2500 K
tool-white_balance-preset-light_presets-listed-kelvin_5600 = 5600 K
tool-white_balance-preset-light_presets-listed-kelvin_6300 = 6300 K
tool-white_balance-preset-light_presets-listed-kelvin_6700 = 6700 K
tool-white_balance-preset-light_presets-listed-kelvin_10000 = 10000 K
tool-white_balance-preset-light_presets-listed-evening_sun = Evening sun
tool-white_balance-preset-light_presets-listed-black_white = Black & white
tool-white_balance-preset-light_presets-listed-kelvin_5500 = 5500 K
tool-white_balance-preset-light_presets-listed-direct_sunlight = Direct sunlight
tool-white_balance-preset-light_presets-listed-neutral_fluorescent = Neutral fluorescent
tool-white_balance-preset-light_presets-listed-high_temp_mercury_vapor = High temp. mercury-vapour
tool-white_balance-preset-light_presets-listed-kelvin_2560 = 2560 K
tool-white_balance-preset-light_presets-listed-kelvin_2630 = 2630 K
tool-white_balance-preset-light_presets-listed-kelvin_2780 = 2780 K
tool-white_balance-preset-light_presets-listed-kelvin_2860 = 2860 K
tool-white_balance-preset-light_presets-listed-kelvin_2940 = 2940 K
tool-white_balance-preset-light_presets-listed-kelvin_3030 = 3030 K
tool-white_balance-preset-light_presets-listed-kelvin_3130 = 3130 K
tool-white_balance-preset-light_presets-listed-kelvin_3230 = 3230 K
tool-white_balance-preset-light_presets-listed-kelvin_3330 = 3330 K
tool-white_balance-preset-light_presets-listed-kelvin_3450 = 3450 K
tool-white_balance-preset-light_presets-listed-kelvin_3570 = 3570 K
tool-white_balance-preset-light_presets-listed-kelvin_3700 = 3700 K
tool-white_balance-preset-light_presets-listed-kelvin_3850 = 3850 K
tool-white_balance-preset-light_presets-listed-kelvin_4000 = 4000 K
tool-white_balance-preset-light_presets-listed-kelvin_4170 = 4170 K
tool-white_balance-preset-light_presets-listed-kelvin_4350 = 4350 K
tool-white_balance-preset-light_presets-listed-kelvin_4550 = 4550 K
tool-white_balance-preset-light_presets-listed-kelvin_4760 = 4760 K
tool-white_balance-preset-light_presets-listed-kelvin_5260 = 5260 K
tool-white_balance-preset-light_presets-listed-kelvin_5560 = 5560 K
tool-white_balance-preset-light_presets-listed-kelvin_5880 = 5880 K
tool-white_balance-preset-light_presets-listed-kelvin_6250 = 6250 K
tool-white_balance-preset-light_presets-listed-kelvin_6670 = 6670 K
tool-white_balance-preset-light_presets-listed-kelvin_7140 = 7140 K
tool-white_balance-preset-light_presets-listed-kelvin_7690 = 7690 K
tool-white_balance-preset-light_presets-listed-kelvin_8330 = 8330 K
tool-white_balance-preset-light_presets-listed-kelvin_9090 = 9090 K
tool-white_balance-preset-light_presets-listed-kelvin_2550 = 2550 K
tool-white_balance-preset-light_presets-listed-kelvin_3200 = 3200 K
tool-white_balance-preset-light_presets-listed-kelvin_4500 = 4500 K
tool-white_balance-preset-light_presets-listed-kelvin_3800 = 3800 K
tool-white_balance-preset-light_presets-listed-kelvin_4300 = 4300 K
tool-white_balance-preset-light_presets-listed-kelvin_5300 = 5300 K
tool-white_balance-preset-light_presets-listed-kelvin_9100 = 9100 K
tool-white_balance-preset-light_presets-listed-kelvin_2950 = 2950 K
tool-white_balance-preset-light_presets-listed-kelvin_7700 = 7700 K
tool-white_balance-preset-light_presets-listed-kelvin_3400 = 3400 K
tool-white_balance-preset-light_presets-listed-kelvin_2650 = 2650 K
tool-white_balance-preset-light_presets-listed-sunny = Sunny
tool-white_balance-preset-light_presets-listed-kelvin_5900 = 5900 K
tool-white_balance-preset-light_presets-listed-kelvin_2850 = 2850 K
tool-white_balance-preset-light_presets-listed-kelvin_3100 = 3100 K
tool-white_balance-preset-light_presets-listed-kelvin_4800 = 4800 K
tool-white_balance-preset-light_presets-listed-kelvin_3600 = 3600 K
tool-white_balance-preset-light_presets-listed-kelvin_8300 = 8300 K
tool-white_balance-preset-light_presets-listed-kelvin_7100 = 7100 K
tool-white_balance-preset-light_presets-listed-kelvin_2800 = 2800 K
tool-white_balance-preset-light_presets-listed-kelvin_4200 = 4200 K
tool-white_balance-preset-light_presets-listed-sodium_vapor_fluorescent = Sodium-vapour fluorescent
tool-white_balance-preset-light_presets-listed-high_temp_mercury_vapor_fluorescent = High temp. mercury-vapour fluorescent
tool-white_balance-preset-light_presets-listed-flash_auto_mode = Flash (auto mode)
tool-white_balance-preset-light_presets-listed-incandescent_warm = Incandescent warm
tool-white_balance-preset-light_presets-listed-kelvin_3900 = 3900 K
tool-white_balance-preset-light_presets-listed-kelvin_6000 = 6000 K
tool-white_balance-preset-light_presets-listed-kelvin_6600 = 6600 K
tool-white_balance-preset-light_presets-listed-kelvin_7500 = 7500 K
tool-white_balance-preset-light_presets-listed-shadow = Shadow
tool-white_balance-preset-light_presets-listed-flash_wb = Flash WB
tool-white_balance-preset-light_presets-listed-d55 = D55
tool-white_balance-preset-light_presets-listed-kelvin_8500 = 8500 K
tool-white_balance-control-light-label = Light
tool-white_balance-control-light-full = Light
tool-white_balance-control-light-promise = The light the photo was taken in. Pick an area that should be neutral, or drag Temperature and Tint.
tool-white_balance-control-light-option-as_shot = As shot
tool-white_balance-control-light-option-picked_area = Pick an area…
tool-white_balance-control-light-option-custom = Custom
tool-white_balance-control-light-option-calibration_reference = Calibration reference
tool-white_balance-control-light-option-daylight = Daylight
tool-white_balance-control-light-option-cloudy = Cloudy
tool-white_balance-control-light-option-tungsten = Tungsten
tool-white_balance-control-light-option-fluorescent = Fluorescent
tool-white_balance-control-light-option-fluorescent_high = Fluorescent high
tool-white_balance-control-light-option-daylight_fluorescent = Daylight fluorescent
tool-white_balance-control-light-option-underwater = Underwater
tool-white_balance-control-light-option-flash = Flash
tool-white_balance-control-light-option-shade = Shade
tool-white_balance-control-light-option-cool_white_fluorescent = Cool white fluorescent
tool-white_balance-control-light-option-white_fluorescent = White fluorescent
tool-white_balance-control-light-option-kelvin_5000 = 5000 K
tool-white_balance-control-light-option-kelvin_6500 = 6500 K
tool-white_balance-control-light-option-warm_white_fluorescent = Warm white fluorescent
tool-white_balance-control-light-option-incandescent = Incandescent
tool-white_balance-control-light-option-day_white_fluorescent = Day white fluorescent
tool-white_balance-control-light-option-kelvin_2700 = 2700 K
tool-white_balance-control-light-option-kelvin_3000 = 3000 K
tool-white_balance-control-light-option-kelvin_3300 = 3300 K
tool-white_balance-control-light-option-kelvin_2500 = 2500 K
tool-white_balance-control-light-option-kelvin_5600 = 5600 K
tool-white_balance-control-light-option-kelvin_6300 = 6300 K
tool-white_balance-control-light-option-kelvin_6700 = 6700 K
tool-white_balance-control-light-option-kelvin_10000 = 10000 K
tool-white_balance-control-light-option-evening_sun = Evening sun
tool-white_balance-control-light-option-black_white = Black & white
tool-white_balance-control-light-option-kelvin_5500 = 5500 K
tool-white_balance-control-light-option-direct_sunlight = Direct sunlight
tool-white_balance-control-light-option-neutral_fluorescent = Neutral fluorescent
tool-white_balance-control-light-option-high_temp_mercury_vapor = High temp. mercury-vapour
tool-white_balance-control-light-option-kelvin_2560 = 2560 K
tool-white_balance-control-light-option-kelvin_2630 = 2630 K
tool-white_balance-control-light-option-kelvin_2780 = 2780 K
tool-white_balance-control-light-option-kelvin_2860 = 2860 K
tool-white_balance-control-light-option-kelvin_2940 = 2940 K
tool-white_balance-control-light-option-kelvin_3030 = 3030 K
tool-white_balance-control-light-option-kelvin_3130 = 3130 K
tool-white_balance-control-light-option-kelvin_3230 = 3230 K
tool-white_balance-control-light-option-kelvin_3330 = 3330 K
tool-white_balance-control-light-option-kelvin_3450 = 3450 K
tool-white_balance-control-light-option-kelvin_3570 = 3570 K
tool-white_balance-control-light-option-kelvin_3700 = 3700 K
tool-white_balance-control-light-option-kelvin_3850 = 3850 K
tool-white_balance-control-light-option-kelvin_4000 = 4000 K
tool-white_balance-control-light-option-kelvin_4170 = 4170 K
tool-white_balance-control-light-option-kelvin_4350 = 4350 K
tool-white_balance-control-light-option-kelvin_4550 = 4550 K
tool-white_balance-control-light-option-kelvin_4760 = 4760 K
tool-white_balance-control-light-option-kelvin_5260 = 5260 K
tool-white_balance-control-light-option-kelvin_5560 = 5560 K
tool-white_balance-control-light-option-kelvin_5880 = 5880 K
tool-white_balance-control-light-option-kelvin_6250 = 6250 K
tool-white_balance-control-light-option-kelvin_6670 = 6670 K
tool-white_balance-control-light-option-kelvin_7140 = 7140 K
tool-white_balance-control-light-option-kelvin_7690 = 7690 K
tool-white_balance-control-light-option-kelvin_8330 = 8330 K
tool-white_balance-control-light-option-kelvin_9090 = 9090 K
tool-white_balance-control-light-option-kelvin_2550 = 2550 K
tool-white_balance-control-light-option-kelvin_3200 = 3200 K
tool-white_balance-control-light-option-kelvin_4500 = 4500 K
tool-white_balance-control-light-option-kelvin_3800 = 3800 K
tool-white_balance-control-light-option-kelvin_4300 = 4300 K
tool-white_balance-control-light-option-kelvin_5300 = 5300 K
tool-white_balance-control-light-option-kelvin_9100 = 9100 K
tool-white_balance-control-light-option-kelvin_2950 = 2950 K
tool-white_balance-control-light-option-kelvin_7700 = 7700 K
tool-white_balance-control-light-option-kelvin_3400 = 3400 K
tool-white_balance-control-light-option-kelvin_2650 = 2650 K
tool-white_balance-control-light-option-sunny = Sunny
tool-white_balance-control-light-option-kelvin_5900 = 5900 K
tool-white_balance-control-light-option-kelvin_2850 = 2850 K
tool-white_balance-control-light-option-kelvin_3100 = 3100 K
tool-white_balance-control-light-option-kelvin_4800 = 4800 K
tool-white_balance-control-light-option-kelvin_3600 = 3600 K
tool-white_balance-control-light-option-kelvin_8300 = 8300 K
tool-white_balance-control-light-option-kelvin_7100 = 7100 K
tool-white_balance-control-light-option-kelvin_2800 = 2800 K
tool-white_balance-control-light-option-kelvin_4200 = 4200 K
tool-white_balance-control-light-option-sodium_vapor_fluorescent = Sodium-vapour fluorescent
tool-white_balance-control-light-option-high_temp_mercury_vapor_fluorescent = High temp. mercury-vapour fluorescent
tool-white_balance-control-light-option-flash_auto_mode = Flash (auto mode)
tool-white_balance-control-light-option-incandescent_warm = Incandescent warm
tool-white_balance-control-light-option-kelvin_3900 = 3900 K
tool-white_balance-control-light-option-kelvin_6000 = 6000 K
tool-white_balance-control-light-option-kelvin_6600 = 6600 K
tool-white_balance-control-light-option-kelvin_7500 = 7500 K
tool-white_balance-control-light-option-shadow = Shadow
tool-white_balance-control-light-option-flash_wb = Flash WB
tool-white_balance-control-light-option-d55 = D55
tool-white_balance-control-light-option-kelvin_8500 = 8500 K
tool-white_balance-control-light-option-unknown = Unknown
tool-white_balance-control-prepare_for_colour_calibration-label = Prepare for Colour Calibration
tool-white_balance-control-prepare_for_colour_calibration-full = Prepare the photo for Colour Calibration
tool-white_balance-control-prepare_for_colour_calibration-promise = Keeps these coefficients a reference for Colour Calibration. Leave on; turn off only for coefficients measured on a D65 screen.
# Why a row is disabled: Light is Calibration reference, with nothing to prepare;
# Colour calibration sets the light, so these rows only prepare the raw; the camera has
# no colour matrix; a monochrome sensor (decision 27).
tool-white_balance-unavailable-calibration_reference = Calibration reference needs no preparation.
tool-white_balance-unavailable-handed_over = The light is set in Colour Calibration. These values only prepare the raw for demosaic.
tool-white_balance-unavailable-no_matrix = Needs a colour profile for this camera; none is available yet.
tool-white_balance-unavailable-monochrome = No white balance on a monochrome sensor.
tool-white_balance-control-temperature-label = Temperature
tool-white_balance-control-temperature-full = Light temperature
tool-white_balance-control-temperature-promise = The colour temperature, in kelvin.
tool-white_balance-control-tint-label = Tint
tool-white_balance-control-tint-full = Light tint
tool-white_balance-control-tint-promise = The colour tint of the light, from green (−) to magenta (+). 0 is neutral.
# The photo's own value, ending the tooltip; $value is it with its unit, "5139 K".
tool-white_balance-control-temperature-default-note = As shot: { $value }
tool-white_balance-control-tint-default-note = As shot: { $value }
# The doubled state's one warning row under Tint (decision 27), its Fix at its end.
tool-white_balance-warning-white_balance_applied_twice = White Balance applied twice
tool-white_balance-warning-white_balance_applied_twice-promise = Colour Calibration adapts from its own light while these coefficients already balance the photo.
tool-white_balance-warning-not_prepared_for_colour_calibration = Not prepared for Colour Calibration
tool-white_balance-warning-not_prepared_for_colour_calibration-promise = Colour Calibration follows these multipliers, so the colours come out off.
tool-white_balance-action-fix-label = Fix
tool-white_balance-action-fix-full = Fix white balance
tool-white_balance-action-fix-promise = Applies the light once. The photo's colours change; Undo brings them back. Leave it if these coefficients were measured on a D65 screen.
tool-white_balance-collapsible-raw_multipliers = Raw multipliers
tool-white_balance-control-red-label = Red
tool-white_balance-control-red-full = Red multiplier
tool-white_balance-control-red-promise = What the raw's red photosites are multiplied by.
tool-white_balance-control-green-label = Green
tool-white_balance-control-green-full = Green multiplier
tool-white_balance-control-green-promise = What the raw's green photosites are multiplied by.
tool-white_balance-control-blue-label = Blue
tool-white_balance-control-blue-full = Blue multiplier
tool-white_balance-control-blue-promise = What the raw's blue photosites are multiplied by.
tool-white_balance-control-emerald-label = Emerald
tool-white_balance-control-emerald-full = Emerald multiplier
tool-white_balance-control-emerald-promise = What a four-colour sensor's emerald photosites are multiplied by.
# The picker, darktable's "from image area", which Light's ◎ and Pick an area… turn on:
# its name in the viewer bar, and its tooltip.
tool-white_balance-picker-spot-label = Pick an area
tool-white_balance-picker-spot-full = White Balance from an area
tool-white_balance-picker-spot-promise = Make an area neutral: drag over something white or grey
# Its picker cursor on the Toolbar (decision 104): its name, and how to use it.
tool-white_balance-cursor-spot-how = Click a neutral area, or drag one

## Lens correction (docs/tools/lens-correction.md): darktable's lens correction, its
## labels and tooltips in British English, for the embedded method, the Lensfun method and the
## manual vignette. The camera's, the lens's and the crop factor's tooltips and the monochrome
## reason are Apertrust's.

tool-lens_correction-title = Lens Correction
    .search = lens correction|vignette|chromatic aberrations|distortion
tool-lens_correction-description = Corrects the lens’s distortion, colour fringes and dark corners, from the corrections the raw carries.
tool-lens_correction-enable = Turn { tool-lens_correction-title } on or off
tool-lens_correction-control-method-label = Correction method
tool-lens_correction-control-method-full = Correction method
tool-lens_correction-control-method-promise = Select a correction method based either on data and algorithms provided by the Lensfun project, or on embedded metadata provided by the camera or software vendor.
tool-lens_correction-control-method-option-embedded_metadata = Embedded metadata
tool-lens_correction-control-method-option-lensfun_database = Lensfun database
tool-lens_correction-control-method-option-only_manual_vignette = Only manual vignette
tool-lens_correction-control-corrections-label = Corrections
tool-lens_correction-control-corrections-full = Corrections
tool-lens_correction-control-corrections-promise = Which corrections to apply.
tool-lens_correction-control-corrections-option-none = None
tool-lens_correction-control-corrections-option-all = All
tool-lens_correction-control-corrections-option-distortion_and_tca = Distortion & TCA
tool-lens_correction-control-corrections-option-distortion_and_vignetting = Distortion & vignetting
tool-lens_correction-control-corrections-option-tca_and_vignetting = TCA & vignetting
tool-lens_correction-control-corrections-option-only_distortion = Only distortion
tool-lens_correction-control-corrections-option-only_tca = Only TCA
tool-lens_correction-control-corrections-option-only_vignetting = Only vignetting
tool-lens_correction-collapsible-fine_tuning = Fine-tuning
tool-lens_correction-control-distortion-label = Distortion
tool-lens_correction-control-distortion-full = Distortion
tool-lens_correction-control-distortion-promise = Tune the warp and chromatic aberration correction.
tool-lens_correction-control-vignetting-label = Vignetting
tool-lens_correction-control-vignetting-full = Vignetting
tool-lens_correction-control-vignetting-promise = Tune the vignette correction.
tool-lens_correction-control-fine_tune_tca_red-label = TCA red
tool-lens_correction-control-fine_tune_tca_red-full = TCA red
tool-lens_correction-control-fine_tune_tca_red-promise = Tune the TCA red correction.
tool-lens_correction-control-fine_tune_tca_blue-label = TCA blue
tool-lens_correction-control-fine_tune_tca_blue-full = TCA blue
tool-lens_correction-control-fine_tune_tca_blue-promise = Tune the TCA blue correction.
tool-lens_correction-control-image_scale-label = Image scale
tool-lens_correction-control-image_scale-full = Image scale
tool-lens_correction-control-image_scale-promise = Image scaling.
tool-lens_correction-control-camera_model-label = Camera model
tool-lens_correction-control-camera_model-full = Camera model
tool-lens_correction-control-camera_model-promise = The camera, as the Lensfun database lists it.
tool-lens_correction-control-camera_model-not_found = This camera isn't in the Lensfun database. Choose one from the list.
tool-lens_correction-control-camera_model-not_detected = No camera information found. Choose one from the list.
tool-lens_correction-control-lens_model-label = Lens model
tool-lens_correction-control-lens_model-full = Lens model
tool-lens_correction-control-lens_model-promise = The lens, as the Lensfun database lists it.
tool-lens_correction-control-lens_model-not_found = No matching lens in the Lensfun database. Choose one from the full list.
tool-lens_correction-control-lens_model-not_detected = No lens information found. Choose one from the list.
tool-lens_correction-control-crop_factor-label = Crop factor
tool-lens_correction-control-crop_factor-full = Crop factor
tool-lens_correction-control-crop_factor-promise = The camera’s crop factor.
tool-lens_correction-control-focal_length-label = Focal length
tool-lens_correction-control-focal_length-full = Focal length
tool-lens_correction-control-focal_length-promise = Focal length (mm).
tool-lens_correction-control-aperture-label = Aperture
tool-lens_correction-control-aperture-full = Aperture
tool-lens_correction-control-aperture-promise = F-number (aperture).
tool-lens_correction-control-distance-label = Distance
tool-lens_correction-control-distance-full = Distance
tool-lens_correction-control-distance-promise = Distance to subject.
tool-lens_correction-focal_length_aperture_and_distance = Focal length, aperture and distance
tool-lens_correction-control-focal_length-refused = Focal length must be above 0 mm.
tool-lens_correction-control-focal_length-unknown = Focal length unknown: type it
tool-lens_correction-control-aperture-refused = Aperture must be above 0.
tool-lens_correction-control-aperture-unknown = Aperture unknown: type it
tool-lens_correction-control-distance-refused = Distance must be above 0 m.
tool-lens_correction-control-target_geometry-label = Target geometry
tool-lens_correction-control-target_geometry-full = Target geometry
tool-lens_correction-control-target_geometry-promise = Target geometry.
tool-lens_correction-control-target_geometry-option-rectilinear = Rectilinear
tool-lens_correction-control-target_geometry-option-fisheye = Fisheye
tool-lens_correction-control-target_geometry-option-panoramic = Panoramic
tool-lens_correction-control-target_geometry-option-equirectangular = Equirectangular
tool-lens_correction-control-target_geometry-option-orthographic = Orthographic
tool-lens_correction-control-target_geometry-option-stereographic = Stereographic
tool-lens_correction-control-target_geometry-option-equisolid_angle = Equisolid angle
tool-lens_correction-control-target_geometry-option-thoby_fisheye = Thoby fisheye
tool-lens_correction-control-scale-label = Scale
tool-lens_correction-control-scale-full = Scale
tool-lens_correction-control-scale-promise = Scale of the corrected image.
tool-lens_correction-action-automatic_scale-label = Automatic scale
tool-lens_correction-action-automatic_scale-full = Automatic scale
tool-lens_correction-action-automatic_scale-promise = Automatic scale to available image size due to Lensfun data.
tool-lens_correction-control-mode-label = Mode
tool-lens_correction-control-mode-full = Mode
tool-lens_correction-control-mode-promise = Correct distortions or apply them.
tool-lens_correction-control-mode-option-correct = Correct
tool-lens_correction-control-mode-option-distort = Distort
tool-lens_correction-control-tca_override-label = TCA override
tool-lens_correction-control-tca_override-full = TCA override
tool-lens_correction-control-tca_override-promise = Override the lens profile’s transverse chromatic aberration with TCA red and TCA blue.
tool-lens_correction-control-tca_red-label = TCA red
tool-lens_correction-control-tca_red-full = TCA red
tool-lens_correction-control-tca_red-promise = Transversal chromatic aberration red.
tool-lens_correction-control-tca_blue-label = TCA blue
tool-lens_correction-control-tca_blue-full = TCA blue
tool-lens_correction-control-tca_blue-promise = Transversal chromatic aberration blue.
tool-lens_correction-collapsible-manual_vignette_correction = Manual vignette correction
tool-lens_correction-control-strength-label = Strength
tool-lens_correction-control-strength-full = Strength
tool-lens_correction-control-strength-promise = Amount of the applied optical vignetting correction.
tool-lens_correction-control-radius-label = Radius
tool-lens_correction-control-radius-full = Radius
tool-lens_correction-control-radius-promise = Radius of uncorrected centre.
tool-lens_correction-control-steepness-label = Steepness
tool-lens_correction-control-steepness-full = Steepness
tool-lens_correction-control-steepness-promise = Steepness of the correction effect outside of radius.
tool-lens_correction-unavailable-not_recorded = This photo’s corrections hold none.
tool-lens_correction-unavailable-method_not_applied = The correction method can’t apply to this photo.
tool-lens_correction-unavailable-lensfun_not_ported = Lensfun database isn’t available yet. Choose Only manual vignette to apply this.
tool-lens_correction-unavailable-monochrome = A monochrome photo has no colour fringes to correct.
tool-lens_correction-warning-database_unavailable = Lens profiles aren’t available in this installation.
tool-lens_correction-warning-database_unavailable-promise = Lensfun’s database can’t be read in this installation, so Lensfun database corrects nothing. The manual vignette correction still applies.
tool-lens_correction-warning-camera_not_detected = Camera not detected: choose it from the list
tool-lens_correction-warning-camera_not_detected-promise = The photo’s metadata doesn’t name its camera. Choose it from Camera model’s list; nothing is corrected until then.
tool-lens_correction-warning-camera_not_found = Camera not in the Lensfun database
tool-lens_correction-warning-camera_not_found-promise = The photo’s camera isn’t in the Lensfun database. Choose your camera from Camera model’s list.
tool-lens_correction-warning-lens_not_detected = Lens not detected: choose it from the list
tool-lens_correction-warning-lens_not_detected-promise = The photo’s metadata doesn’t name its lens. Choose it from Lens model’s list, then type its focal length and aperture.
tool-lens_correction-warning-lens_not_found = Lens not in the Lensfun database
tool-lens_correction-warning-lens_not_found-promise = The photo’s lens isn’t in the Lensfun database for this camera. Choose your lens from Lens model’s list.
tool-lens_correction-warning-shading_overcorrected = Vignetting may be overcorrected
tool-lens_correction-warning-shading_overcorrected-promise = The camera’s shading compensation already corrected vignetting in the raw data, and Lensfun corrects it again on top of that, possibly brightening the corners. Leave vignetting out of the corrections, or turn shading compensation off in the camera for future shots.

## Rotate and perspective (docs/tools/rotate-and-perspective.md): darktable's rotate and
## perspective, its labels and tooltips in British English. The margins, which no row
## shows, and the words of Freehand rotation, Straighten and the structure cursors, are Apertrust's.

tool-rotate_and_perspective-title = Rotate and Perspective
    .search = rotate and perspective|rotation|keystone|distortion|crop|reframe
tool-rotate_and_perspective-description = Levels a tilted photo and straightens lines that converge. Reach for it when a horizon slopes or buildings lean back.
tool-rotate_and_perspective-enable = Turn { tool-rotate_and_perspective-title } on or off
tool-rotate_and_perspective-control-rotation-label = Rotation
tool-rotate_and_perspective-control-rotation-full = Rotation
tool-rotate_and_perspective-control-rotation-promise = Rotate image.
tool-rotate_and_perspective-cursor-freehand_rotation = Freehand rotation
tool-rotate_and_perspective-cursor-freehand_rotation-how = Drag to rotate, inside the crop area in Original format to move it, or right-drag along a line that should be level or upright.
tool-rotate_and_perspective-cursor-straighten = Straighten
tool-rotate_and_perspective-cursor-straighten-how = Straightens the photo automatically.
tool-rotate_and_perspective-control-automatic_cropping-label = Automatic cropping
tool-rotate_and_perspective-control-automatic_cropping-full = Automatic cropping
tool-rotate_and_perspective-control-automatic_cropping-promise = Automatically crop to avoid black edges.
tool-rotate_and_perspective-control-automatic_cropping-option-off = Off
tool-rotate_and_perspective-control-automatic_cropping-option-largest_area = Largest area
tool-rotate_and_perspective-control-automatic_cropping-option-original_format = Original format
tool-rotate_and_perspective-control-automatic_cropping-fallback = Automatic cropping failed.
tool-rotate_and_perspective-group-structure = Structure
tool-rotate_and_perspective-cursor-vertical = Vertical
tool-rotate_and_perspective-cursor-vertical-how = Drag each end onto an edge that should be upright.
tool-rotate_and_perspective-cursor-horizontal = Horizontal
tool-rotate_and_perspective-cursor-horizontal-how = Drag both lines onto edges that should be level.
tool-rotate_and_perspective-cursor-rectangle = Rectangle
tool-rotate_and_perspective-cursor-rectangle-how = Drag each corner onto a corner of a rectangle in the photo, such as a facade's.
tool-rotate_and_perspective-action-auto-label = Auto
tool-rotate_and_perspective-action-auto-full = Auto
tool-rotate_and_perspective-action-auto-promise = Automatically analyse line structure in image. Ctrl+click for an additional edge enhancement, Shift+click for an additional detail enhancement, Ctrl+Shift+click for both.
tool-rotate_and_perspective-collapsible-manual_perspective = Manual perspective
tool-rotate_and_perspective-control-lens_shift_vertical-label = Lens shift (vertical)
tool-rotate_and_perspective-control-lens_shift_vertical-full = Lens shift (vertical)
tool-rotate_and_perspective-control-lens_shift_vertical-promise = Apply lens shift correction in one direction.
tool-rotate_and_perspective-control-lens_shift_vertical-label-turned = Lens shift (horizontal)
tool-rotate_and_perspective-control-lens_shift_vertical-full-turned = Lens shift (horizontal)
tool-rotate_and_perspective-control-lens_shift_horizontal-label = Lens shift (horizontal)
tool-rotate_and_perspective-control-lens_shift_horizontal-full = Lens shift (horizontal)
tool-rotate_and_perspective-control-lens_shift_horizontal-promise = Apply lens shift correction in one direction.
tool-rotate_and_perspective-control-lens_shift_horizontal-label-turned = Lens shift (vertical)
tool-rotate_and_perspective-control-lens_shift_horizontal-full-turned = Lens shift (vertical)
tool-rotate_and_perspective-control-shear-label = Shear
tool-rotate_and_perspective-control-shear-full = Shear
tool-rotate_and_perspective-control-shear-promise = Shear the image along one diagonal.
tool-rotate_and_perspective-control-lens_model-label = Lens model
tool-rotate_and_perspective-control-lens_model-full = Lens model
tool-rotate_and_perspective-control-lens_model-promise = Lens model of the perspective correction: generic or according to the focal length.
tool-rotate_and_perspective-control-lens_model-option-generic = Generic
tool-rotate_and_perspective-control-lens_model-option-specific = Specific
tool-rotate_and_perspective-control-focal_length-label = Focal length
tool-rotate_and_perspective-control-focal_length-full = Focal length
tool-rotate_and_perspective-control-focal_length-promise = Focal length of the lens, default value set from EXIF data if available.
tool-rotate_and_perspective-control-crop_factor-label = Crop factor
tool-rotate_and_perspective-control-crop_factor-full = Crop factor
tool-rotate_and_perspective-control-crop_factor-promise = Crop factor of the camera sensor, default value set from EXIF data if available, manual setting is often required.
tool-rotate_and_perspective-control-aspect_adjust-label = Aspect adjust
tool-rotate_and_perspective-control-aspect_adjust-full = Aspect adjust
tool-rotate_and_perspective-control-aspect_adjust-promise = Adjust aspect ratio of image by horizontal and vertical scaling.
tool-rotate_and_perspective-control-left_edge-label = Left edge
tool-rotate_and_perspective-control-left_edge-full = Crop's left edge
tool-rotate_and_perspective-control-left_edge-promise = Where the crop's left edge lies, a share of the corrected photo's width. Automatic cropping sets it.
tool-rotate_and_perspective-control-right_edge-label = Right edge
tool-rotate_and_perspective-control-right_edge-full = Crop's right edge
tool-rotate_and_perspective-control-right_edge-promise = Where the crop's right edge lies, a share of the corrected photo's width. Automatic cropping sets it.
tool-rotate_and_perspective-control-top_edge-label = Top edge
tool-rotate_and_perspective-control-top_edge-full = Crop's top edge
tool-rotate_and_perspective-control-top_edge-promise = Where the crop's top edge lies, a share of the corrected photo's height. Automatic cropping sets it.
tool-rotate_and_perspective-control-bottom_edge-label = Bottom edge
tool-rotate_and_perspective-control-bottom_edge-full = Crop's bottom edge
tool-rotate_and_perspective-control-bottom_edge-promise = Where the crop's bottom edge lies, a share of the corrected photo's height. Automatic cropping sets it.

## Orientation (docs/tools/orientation.md): darktable's orientation, its label, its
## buttons and its orientations by darktable's names in British English. darktable shows
## the stored orientation under its Transform label only as the photo itself.

tool-orientation-title = Orientation
    .search = orientation|rotation|flip|mirror
tool-orientation-description = Turns the photo a quarter turn at a time, or mirrors it. Reach for it when a photo shows on its side.
tool-orientation-enable = Turn { tool-orientation-title } on or off
tool-orientation-control-transform-label = Transform
tool-orientation-control-transform-full = Transform
tool-orientation-control-transform-promise = Flip or rotate the image by steps of 90°.
tool-orientation-control-transform-option-autodetect = Autodetect
tool-orientation-control-transform-option-no_rotation = No rotation
tool-orientation-control-transform-option-flip_vertically = Flip vertically
tool-orientation-control-transform-option-flip_horizontally = Flip horizontally
tool-orientation-control-transform-option-rotate_180 = Rotate 180°
tool-orientation-control-transform-option-transpose = Transpose
tool-orientation-control-transform-option-rotate_minus_90 = Rotate −90°
tool-orientation-control-transform-option-rotate_90 = Rotate 90°
tool-orientation-control-transform-option-transverse = Transverse
tool-orientation-action-rotate_90_anticlockwise-label = Rotate 90° anticlockwise
tool-orientation-action-rotate_90_anticlockwise-full = Rotate 90° anticlockwise
    .toolbar = Rotate left
    .menu = Rotate 90° Anticlockwise
tool-orientation-action-rotate_90_anticlockwise-promise = Rotate the image 90° anticlockwise.
tool-orientation-action-rotate_90_clockwise-label = Rotate 90° clockwise
tool-orientation-action-rotate_90_clockwise-full = Rotate 90° clockwise
    .toolbar = Rotate right
    .menu = Rotate 90° Clockwise
tool-orientation-action-rotate_90_clockwise-promise = Rotate the image 90° clockwise.
tool-orientation-action-flip_horizontally-label = Flip horizontally
tool-orientation-action-flip_horizontally-full = Flip horizontally
    .menu = Flip Horizontally
tool-orientation-action-flip_horizontally-promise = Mirror the image left to right.
tool-orientation-action-flip_vertically-label = Flip vertically
tool-orientation-action-flip_vertically-full = Flip vertically
    .menu = Flip Vertically
tool-orientation-action-flip_vertically-promise = Mirror the image top to bottom.
## Its four buttons as cursors of the well's Geometry group (decision 161), named as the
## buttons are.
tool-orientation-cursor-rotate_90_anticlockwise = { tool-orientation-action-rotate_90_anticlockwise-full }
tool-orientation-cursor-rotate_90_anticlockwise-how = Click the photo to rotate it 90° anticlockwise.
tool-orientation-cursor-rotate_90_clockwise = { tool-orientation-action-rotate_90_clockwise-full }
tool-orientation-cursor-rotate_90_clockwise-how = Click the photo to rotate it 90° clockwise.
tool-orientation-cursor-flip_horizontally = { tool-orientation-action-flip_horizontally-full }
tool-orientation-cursor-flip_horizontally-how = Click the photo to mirror it left to right.
tool-orientation-cursor-flip_vertically = { tool-orientation-action-flip_vertically-full }
tool-orientation-cursor-flip_vertically-how = Click the photo to mirror it top to bottom.

## Exposure (docs/tools/exposure.md): darktable's exposure, its labels and tooltips in
## British English. The promises of Exposure and Undo exposure compensation are its
## invariants table's, Black level correction's the redesign's (decision 88).

tool-exposure-title = Exposure
    .search = exposure
tool-exposure-description = Brightens or darkens the photo as if you had exposed it differently in the camera, keeping its colours. Usually the first tool to reach for.
tool-exposure-enable = Turn { tool-exposure-title } on or off
tool-exposure-auto_adjust = Set the exposure from the photo
tool-exposure-auto_adjust-automatic = Automatic mode already sets the exposure
tool-exposure-control-mode-label = Mode
tool-exposure-control-mode-full = Mode
tool-exposure-control-mode-promise = Manual sets the exposure by hand. Automatic sets it from each photo's raw histogram, to even out the exposure of a series.
tool-exposure-control-mode-option-manual = Manual
tool-exposure-control-mode-option-automatic = Automatic
# The switch's Automatic, drawn disabled on an image that is not a raw (decision 88).
tool-exposure-control-mode-option-automatic-unavailable = Automatic needs a raw photo's histogram
tool-exposure-control-undo_exposure_compensation-label = Undo exposure compensation
tool-exposure-control-undo_exposure_compensation-full = Undo exposure compensation
tool-exposure-control-undo_exposure_compensation-promise = Undoes the exposure compensation set on the camera (darktable's Compensate camera exposure).
# The camera's bias after the label, no brackets; $value is it with its unit, "−⅔ EV".
tool-exposure-control-undo_exposure_compensation-label-value = { $value }
tool-exposure-control-undo_highlight_protection-label = Undo highlight protection
tool-exposure-control-undo_highlight_protection-full = Undo highlight protection
tool-exposure-control-undo_highlight_protection-promise = Removes the camera's hidden exposure bias in HDR, highlight preservation, dynamic range or HLG tone mode (darktable's Highlight preservation mode). On an image with a bias, it needs tone mapping, such as sigmoid, to avoid blown-out highlights.
# The exposure the camera held back after the label, no brackets; $value is it with its
# unit, "+1.0 EV".
tool-exposure-control-undo_highlight_protection-label-value = { $value }
tool-exposure-control-exposure-label = Exposure
tool-exposure-control-exposure-full = Exposure
tool-exposure-control-exposure-promise = Adjusts the exposure correction.
# Automatic mode's rows as redesigned (decision 88), the tooltips of the first two starting
# with darktable's name for them: Percentile and Target level.
tool-exposure-control-meter_at-label = Meter at
tool-exposure-control-meter_at-full = Meter at
tool-exposure-control-meter_at-promise = Percentile: the point of the raw histogram measured; 50 % is the median
tool-exposure-control-place_at-label = Place at
tool-exposure-control-place_at-full = Place at
tool-exposure-control-place_at-promise = Target level: where that point lands, in EV below white
tool-exposure-computed-computed_exposure-label = Exposure applied
tool-exposure-computed-computed_exposure-promise = The exposure automatic mode computed for this photo from its histogram
tool-exposure-control-black_level_correction-label = Black level correction
tool-exposure-control-black_level_correction-full = Black level correction
tool-exposure-control-black_level_correction-promise = For lifting clipped blacks, not for deeper blacks: use AgX's Black point
# Picker target, under Exposure, in place of darktable's area exposure mapping (decision
# 88): what the picker makes of the area picked, each option's tooltip saying what it does.
tool-exposure-collapsible-picker = Picker
tool-exposure-setting-picker_target-label = Target
tool-exposure-setting-picker_target-full = Picker target
tool-exposure-setting-picker_target-promise = What Exposure's picker makes of the area you pick.
tool-exposure-setting-picker_target-option-middle_grey = Middle grey
tool-exposure-setting-picker_target-option-lightness = Lightness
tool-exposure-setting-picker_target-option-reference = Reference
tool-exposure-setting-picker_target-option-middle_grey-promise = The picked area becomes a normal mid-tone (L 50 %)
tool-exposure-setting-picker_target-option-lightness-promise = The picked area becomes the brightness you set
tool-exposure-setting-picker_target-option-reference-promise = The picked area matches the one measured on another photo
# Lightness, under Picker target while Lightness is chosen.
tool-exposure-setting-lightness-label = Lightness
tool-exposure-setting-lightness-full = Target lightness
tool-exposure-setting-lightness-promise = The lightness the picked area is given, CIE L*
# Exposure's picker on its quad. Its tooltip and its hint over the photo say what a pick
# will do, by Picker target's option; $lightness is Lightness, $reference_lightness the
# reference's L, in the language's numbers, and $reference_photo the name of the photo it was
# measured on. The button's name is the same words, its action. With Reference chosen and
# none set, it is disabled, saying why.
tool-exposure-picker-exposure-promise-middle_grey = Make an area middle grey
tool-exposure-picker-exposure-hint-middle_grey = Make an area middle grey
tool-exposure-picker-exposure-promise-lightness = Make an area L { $lightness } %
tool-exposure-picker-exposure-hint-lightness = Make an area L { $lightness } %
tool-exposure-picker-exposure-promise-reference = Match an area to { $reference_photo } (L { $reference_lightness } %)
tool-exposure-picker-exposure-hint-reference = Match an area to { $reference_photo } (L { $reference_lightness } %)
# A reference whose photo is not known, as one --conf gives.
tool-exposure-picker-exposure-promise-reference-no-photo = Match an area to L { $reference_lightness } %
tool-exposure-picker-exposure-hint-reference-no-photo = Match an area to L { $reference_lightness } %
# A reference measured on the photo that is open.
tool-exposure-picker-exposure-promise-reference-this-photo = Match an area to this photo (L { $reference_lightness } %)
tool-exposure-picker-exposure-hint-reference-this-photo = Match an area to this photo (L { $reference_lightness } %)
tool-exposure-picker-exposure-unavailable = Set a reference first, with the picker on the Reference row
# Added to a short pick's tooltip where the pick moved Black level correction too.
tool-exposure-picker-exposure-short-black = Black level was moved to keep black below white
# Its picker cursor on the Toolbar (decision 104): its name; how to use it is the
# picker's promise for Picker target.
# The reference row's picker (decision 88): its label the row's, its name its action.
tool-exposure-picker-reference-label = Reference
tool-exposure-picker-reference-full = Set the reference from an area
tool-exposure-picker-reference-promise = Set the reference from an area
tool-exposure-picker-reference-hint = Drag over the area to keep as the reference
# Its picker cursor on the Toolbar (decision 104): its name and how to use it.
tool-exposure-cursor-reference-how = Click an area to keep as the reference, or drag one

## Colour calibration (docs/tools/colour-calibration.md): darktable's color calibration,
## over two tabs, Adaptation and Mixer. Its words are darktable's, the adaptation's and the area
## colour mapping's promises its tooltips; darktable gives its other CAT controls none, so
## their promises say what each describes.

tool-colour_calibration-title = Colour Calibration
    .search = color calibration|channel mixer|white balance|monochrome
tool-colour_calibration-description = Sets the colour of the light, mixes the colour channels, or turns the photo black and white as film would. Reach for it to remove a colour cast.
tool-colour_calibration-auto_adjust = Set the light from the photo
tool-colour_calibration-auto_adjust-no_reading = No light measured: White Balance is off, or the photo is too large for the graphics card
tool-colour_calibration-auto_adjust-no_neutral = No neutral area found in the photo; pick one with the picker
tool-colour_calibration-auto_adjust-no_adaptation = Choose a method other than None to set the light
tool-colour_calibration-enable = Turn { tool-colour_calibration-title } on or off
tool-colour_calibration-tab-adaptation = Adaptation
tool-colour_calibration-tab-mixer = Mixer
tool-colour_calibration-control-method-label = Method
tool-colour_calibration-control-method-full = Method
tool-colour_calibration-control-method-promise = How the light is adapted to white, and the colour space the tool works in. Best (CAT16, 2016) is more robust and accurate. Classic (Bradford, 1985) is consistent with the ICC v4 toolchain. Original (non-linear Bradford, 1985) can give better results than Classic, but is unreliable. Simple (XYZ) is a simple scaling in XYZ space, not recommended in general. None disables any adaptation and uses the pipeline's working RGB.
tool-colour_calibration-control-method-option-classic = Classic (Bradford)
tool-colour_calibration-control-method-option-best = Best (CAT16)
tool-colour_calibration-control-method-option-original = Original (Bradford)
tool-colour_calibration-control-method-option-simple = Simple (XYZ)
tool-colour_calibration-control-method-option-none = None
tool-colour_calibration-control-light-label = Light
tool-colour_calibration-control-light-full = Light
tool-colour_calibration-control-light-promise = The light the scene was lit by, which the adaptation turns into white: a standard light, one at a temperature, the camera's own or a custom colour.
tool-colour_calibration-control-light-option-no_correction = No correction (D50)
tool-colour_calibration-control-light-option-tungsten = Tungsten
tool-colour_calibration-control-light-option-daylight = Daylight
tool-colour_calibration-control-light-option-equal_energy = Equal energy
tool-colour_calibration-control-light-option-fluorescent = Fluorescent
tool-colour_calibration-control-light-option-led = LED (LED light)
tool-colour_calibration-control-light-option-black_body = Black body
tool-colour_calibration-control-light-option-custom = Custom
tool-colour_calibration-control-light-option-as_shot = As shot
tool-colour_calibration-control-light-option-from_white_balance = From White Balance
tool-colour_calibration-control-fluorescent_type-label = Fluorescent type
tool-colour_calibration-control-fluorescent_type-full = Fluorescent type
tool-colour_calibration-control-fluorescent_type-promise = Which CIE fluorescent light lit the scene.
tool-colour_calibration-control-fluorescent_type-option-f1 = F1 (Daylight 6430 K) – medium CRI
tool-colour_calibration-control-fluorescent_type-option-f2 = F2 (Cool White 4230 K) – medium CRI
tool-colour_calibration-control-fluorescent_type-option-f3 = F3 (White 3450 K) – medium CRI
tool-colour_calibration-control-fluorescent_type-option-f4 = F4 (Warm White 2940 K) – medium CRI
tool-colour_calibration-control-fluorescent_type-option-f5 = F5 (Daylight 6350 K) – medium CRI
tool-colour_calibration-control-fluorescent_type-option-f6 = F6 (Lite White 4150 K) – medium CRI
tool-colour_calibration-control-fluorescent_type-option-f7 = F7 (D65 simulator 6500 K) – high CRI
tool-colour_calibration-control-fluorescent_type-option-f8 = F8 (D50 simulator 5000 K) – high CRI
tool-colour_calibration-control-fluorescent_type-option-f9 = F9 (Cool White Deluxe 4150 K) – high CRI
tool-colour_calibration-control-fluorescent_type-option-f10 = F10 (Tuned RGB 5000 K) – low CRI
tool-colour_calibration-control-fluorescent_type-option-f11 = F11 (Tuned RGB 4000 K) – low CRI
tool-colour_calibration-control-fluorescent_type-option-f12 = F12 (Tuned RGB 3000 K) – low CRI
tool-colour_calibration-control-led_type-label = LED type
tool-colour_calibration-control-led_type-full = LED type
tool-colour_calibration-control-led_type-promise = Which CIE LED light lit the scene.
tool-colour_calibration-control-led_type-option-b1 = B1 (Blue 2733 K)
tool-colour_calibration-control-led_type-option-b2 = B2 (Blue 2998 K)
tool-colour_calibration-control-led_type-option-b3 = B3 (Blue 4103 K)
tool-colour_calibration-control-led_type-option-b4 = B4 (Blue 5109 K)
tool-colour_calibration-control-led_type-option-b5 = B5 (Blue 6598 K)
tool-colour_calibration-control-led_type-option-bh1 = BH1 (Blue-Red hybrid 2851 K)
tool-colour_calibration-control-led_type-option-rgb1 = RGB1 (RGB 2840 K)
tool-colour_calibration-control-led_type-option-v1 = V1 (Violet 2724 K)
tool-colour_calibration-control-led_type-option-v2 = V2 (Violet 4070 K)
tool-colour_calibration-control-temperature-label = Temperature
tool-colour_calibration-control-temperature-full = Light temperature
tool-colour_calibration-control-temperature-promise = The temperature of the light, on the daylight locus or the black body's.
tool-colour_calibration-control-x-label = x
tool-colour_calibration-control-x-full = Light x
tool-colour_calibration-control-x-promise = The light's CIE 1931 x, as the pipeline sees it. Hue and chroma show it.
tool-colour_calibration-control-y-label = y
tool-colour_calibration-control-y-full = Light y
tool-colour_calibration-control-y-promise = The light's CIE 1931 y, as the pipeline sees it. Hue and chroma show it.
tool-colour_calibration-control-hue-label = Hue
tool-colour_calibration-control-hue-full = Light hue
tool-colour_calibration-control-hue-promise = The colour of the light, around the pipeline's white.
tool-colour_calibration-control-chroma-label = Chroma
tool-colour_calibration-control-chroma-full = Light chroma
tool-colour_calibration-control-chroma-promise = How far the light is from the pipeline's white. 0 = white.
tool-colour_calibration-control-gamut_compression-label = Gamut compression
tool-colour_calibration-control-gamut_compression-full = Gamut compression
tool-colour_calibration-control-gamut_compression-promise = Pulls back colours too intense to show, such as neon and stage lights.
tool-colour_calibration-control-clip_out_of_range_colours-label = Clip out-of-range colours
tool-colour_calibration-control-clip_out_of_range_colours-full = Clip out-of-range colours
tool-colour_calibration-control-clip_out_of_range_colours-promise = Clips the negative RGB values the adaptation leaves outside the gamut.
# The readout row, darktable's CCT, the illuminant's colour and its picker, on the Adaptation tab
# while the adaptation is not none.
tool-colour_calibration-readout-cct-daylight = ≈ { $value } K (daylight)
tool-colour_calibration-readout-cct-daylight-promise = Approximated correlated colour temperature. This light can be accurately modelled by a daylight spectrum, so its temperature is relevant and meaningful with Daylight.
tool-colour_calibration-readout-cct-black_body = ≈ { $value } K (black body)
tool-colour_calibration-readout-cct-black_body-promise = Approximated correlated colour temperature. This light can be accurately modelled by a black body spectrum, so its temperature is relevant and meaningful with Black body.
tool-colour_calibration-readout-cct-invalid = ≈ { $value } K, no exact match
tool-colour_calibration-readout-cct-invalid-promise = Approximated correlated colour temperature. This light cannot be accurately modelled by a daylight or black body spectrum, so its temperature is not relevant and meaningful and you need to use a custom light.
tool-colour_calibration-readout-cct-undefined = No kelvin fits this light
tool-colour_calibration-readout-cct-undefined-promise = The approximated correlated colour temperature cannot be computed at all, so you need to use a custom light.
tool-colour_calibration-readout-cct-swatch = This is the colour of the scene light before chromatic adaptation. This colour will be turned into pure white by the adaptation.
tool-colour_calibration-picker-light-label = Light from an area
# Its picker cursor on the Toolbar (decision 104): its name; how to use it follows the picker's words.
# What the picker does with the area, by Target (decision 27): its tooltip and its hint over the
# photo, the settings $target_lightness, $target_hue and $target_chroma, the reference's
# $reference_lightness, $reference_hue, $reference_chroma and its photo's name $reference_photo.
tool-colour_calibration-picker-light-promise-neutral = Make an area neutral
tool-colour_calibration-picker-light-hint-neutral = Make an area neutral
tool-colour_calibration-picker-light-promise-colour = Give an area hue { $target_hue }°, chroma { $target_chroma }
tool-colour_calibration-picker-light-hint-colour = Give an area hue { $target_hue }°, chroma { $target_chroma }
tool-colour_calibration-picker-light-promise-reference = Match an area to { $reference_photo }
tool-colour_calibration-picker-light-hint-reference = Match an area to { $reference_photo }
# A reference with no photo known, as one set with --conf, and one measured on the open photo.
tool-colour_calibration-picker-light-promise-reference-no-photo = Match an area to hue { $reference_hue }°, chroma { $reference_chroma }
tool-colour_calibration-picker-light-hint-reference-no-photo = Match an area to hue { $reference_hue }°, chroma { $reference_chroma }
tool-colour_calibration-picker-light-promise-reference-this-photo = Match an area to this photo
tool-colour_calibration-picker-light-hint-reference-this-photo = Match an area to this photo
tool-colour_calibration-picker-light-unavailable = Set a reference first, with the picker on the Reference row
# The Reference row's picker, which measures an area to keep as the reference.
tool-colour_calibration-picker-reference-label = Reference
tool-colour_calibration-picker-reference-full = Set the reference from an area
tool-colour_calibration-picker-reference-promise = Set the reference from an area
tool-colour_calibration-picker-reference-hint = Drag over the area to keep as the reference
# The doubled state's warning under Light (decision 27), with Show Tool.
tool-colour_calibration-warning-white_balance_applied_twice = White Balance applied twice
tool-colour_calibration-warning-white_balance_applied_twice-promise = White Balance's coefficients already balance the photo, and this light balances it again.
tool-colour_calibration-show-white_balance-label = Show Tool
tool-colour_calibration-show-white_balance-full = Show White Balance
tool-colour_calibration-show-white_balance-promise = Shows White Balance, where it is fixed.

# The Picker group's settings (decision 27), darktable's area colour mapping drawn as
# Exposure's picker settings are, kept in settings and never in an edit, which the pickers read.
tool-colour_calibration-collapsible-picker = Picker
tool-colour_calibration-setting-picker_target-label = Target
tool-colour_calibration-setting-picker_target-full = Picker target
tool-colour_calibration-setting-picker_target-promise = What the picker makes of the area you pick.
tool-colour_calibration-setting-picker_target-option-neutral = Neutral
tool-colour_calibration-setting-picker_target-option-colour = Colour
tool-colour_calibration-setting-picker_target-option-reference = Reference
tool-colour_calibration-setting-picker_target-option-neutral-promise = The picked area becomes neutral grey
tool-colour_calibration-setting-picker_target-option-colour-promise = The picked area takes the hue and chroma you set
tool-colour_calibration-setting-picker_target-option-reference-promise = The picked area matches the one measured on another photo
tool-colour_calibration-setting-target_lightness-label = Lightness
tool-colour_calibration-setting-target_lightness-full = Target lightness
tool-colour_calibration-setting-target_lightness-promise = The target colour's lightness, CIE L*; a pick changes an area's colour, not its lightness
tool-colour_calibration-setting-target_hue-label = Hue
tool-colour_calibration-setting-target_hue-full = Target hue
tool-colour_calibration-setting-target_hue-promise = The hue the picked area is given
tool-colour_calibration-setting-target_chroma-label = Chroma
tool-colour_calibration-setting-target_chroma-full = Target chroma
tool-colour_calibration-setting-target_chroma-promise = How colourful the picked area becomes; 0 is grey
tool-colour_calibration-setting-include_the_mixer-label = Include the Mixer
tool-colour_calibration-setting-include_the_mixer-full = Include the Mixer
tool-colour_calibration-setting-include_the_mixer-promise = Works out the pick with the Mixer's mix taken into account.

tool-colour_calibration-collapsible-red = Red
tool-colour_calibration-collapsible-green = Green
tool-colour_calibration-collapsible-blue = Blue
tool-colour_calibration-collapsible-colourfulness = Colourfulness
tool-colour_calibration-collapsible-brightness = Brightness
tool-colour_calibration-collapsible-black_and_white = Black & white
tool-colour_calibration-control-red_from_red-label = From red
tool-colour_calibration-control-red_from_red-full = Red, from red
tool-colour_calibration-control-red_from_red-promise = How much of the input's red the output's red takes. 1 = untouched.
tool-colour_calibration-control-red_from_green-label = From green
tool-colour_calibration-control-red_from_green-full = Red, from green
tool-colour_calibration-control-red_from_green-promise = How much of the input's green the output's red takes. 0 = untouched.
tool-colour_calibration-control-red_from_blue-label = From blue
tool-colour_calibration-control-red_from_blue-full = Red, from blue
tool-colour_calibration-control-red_from_blue-promise = How much of the input's blue the output's red takes. 0 = untouched.
tool-colour_calibration-control-red_balanced-label = Balanced
tool-colour_calibration-control-red_balanced-full = Red, balanced
tool-colour_calibration-control-red_balanced-promise = Keeps the three at a sum of 1, so the mix shifts colour, not brightness.
tool-colour_calibration-control-green_from_red-label = From red
tool-colour_calibration-control-green_from_red-full = Green, from red
tool-colour_calibration-control-green_from_red-promise = How much of the input's red the output's green takes. 0 = untouched.
tool-colour_calibration-control-green_from_green-label = From green
tool-colour_calibration-control-green_from_green-full = Green, from green
tool-colour_calibration-control-green_from_green-promise = How much of the input's green the output's green takes. 1 = untouched.
tool-colour_calibration-control-green_from_blue-label = From blue
tool-colour_calibration-control-green_from_blue-full = Green, from blue
tool-colour_calibration-control-green_from_blue-promise = How much of the input's blue the output's green takes. 0 = untouched.
tool-colour_calibration-control-green_balanced-label = Balanced
tool-colour_calibration-control-green_balanced-full = Green, balanced
tool-colour_calibration-control-green_balanced-promise = Keeps the three at a sum of 1, so the mix shifts colour, not brightness.
tool-colour_calibration-control-blue_from_red-label = From red
tool-colour_calibration-control-blue_from_red-full = Blue, from red
tool-colour_calibration-control-blue_from_red-promise = How much of the input's red the output's blue takes. 0 = untouched.
tool-colour_calibration-control-blue_from_green-label = From green
tool-colour_calibration-control-blue_from_green-full = Blue, from green
tool-colour_calibration-control-blue_from_green-promise = How much of the input's green the output's blue takes. 0 = untouched.
tool-colour_calibration-control-blue_from_blue-label = From blue
tool-colour_calibration-control-blue_from_blue-full = Blue, from blue
tool-colour_calibration-control-blue_from_blue-promise = How much of the input's blue the output's blue takes. 1 = untouched.
tool-colour_calibration-control-blue_balanced-label = Balanced
tool-colour_calibration-control-blue_balanced-full = Blue, balanced
tool-colour_calibration-control-blue_balanced-promise = Keeps the three at a sum of 1, so the mix shifts colour, not brightness.
tool-colour_calibration-control-colourfulness_red-label = Red
tool-colour_calibration-control-colourfulness_red-full = Colourfulness, red
tool-colour_calibration-control-colourfulness_red-promise = Makes colours more or less colourful by their red, keeping their brightness. 0 = untouched.
tool-colour_calibration-control-colourfulness_green-label = Green
tool-colour_calibration-control-colourfulness_green-full = Colourfulness, green
tool-colour_calibration-control-colourfulness_green-promise = Makes colours more or less colourful by their green, keeping their brightness. 0 = untouched.
tool-colour_calibration-control-colourfulness_blue-label = Blue
tool-colour_calibration-control-colourfulness_blue-full = Colourfulness, blue
tool-colour_calibration-control-colourfulness_blue-promise = Makes colours more or less colourful by their blue, keeping their brightness. 0 = untouched.
tool-colour_calibration-control-colourfulness_balanced-label = Balanced
tool-colour_calibration-control-colourfulness_balanced-full = Colourfulness, balanced
tool-colour_calibration-control-colourfulness_balanced-promise = Takes the three weights' mean from each, so the average colour keeps its colourfulness.
tool-colour_calibration-control-brightness_red-label = Red
tool-colour_calibration-control-brightness_red-full = Brightness, red
tool-colour_calibration-control-brightness_red-promise = Brightens or darkens each pixel by its red. 0 = untouched.
tool-colour_calibration-control-brightness_green-label = Green
tool-colour_calibration-control-brightness_green-full = Brightness, green
tool-colour_calibration-control-brightness_green-promise = Brightens or darkens each pixel by its green. 0 = untouched.
tool-colour_calibration-control-brightness_blue-label = Blue
tool-colour_calibration-control-brightness_blue-full = Brightness, blue
tool-colour_calibration-control-brightness_blue-promise = Brightens or darkens each pixel by its blue. 0 = untouched.
tool-colour_calibration-control-brightness_balanced-label = Balanced
tool-colour_calibration-control-brightness_balanced-full = Brightness, balanced
tool-colour_calibration-control-brightness_balanced-promise = Takes the three weights' mean from each, so the average colour keeps its brightness.
tool-colour_calibration-control-black_and_white_red-label = Red
tool-colour_calibration-control-black_and_white_red-full = Black & white, red
tool-colour_calibration-control-black_and_white_red-promise = How much of the input's red the grey takes. Any weight off 0 makes the photo grey. 0 = untouched.
tool-colour_calibration-control-black_and_white_green-label = Green
tool-colour_calibration-control-black_and_white_green-full = Black & white, green
tool-colour_calibration-control-black_and_white_green-promise = How much of the input's green the grey takes. Any weight off 0 makes the photo grey. 0 = untouched.
tool-colour_calibration-control-black_and_white_blue-label = Blue
tool-colour_calibration-control-black_and_white_blue-full = Black & white, blue
tool-colour_calibration-control-black_and_white_blue-promise = How much of the input's blue the grey takes. Any weight off 0 makes the photo grey. 0 = untouched.
tool-colour_calibration-control-black_and_white_balanced-label = Balanced
tool-colour_calibration-control-black_and_white_balanced-full = Black & white, balanced
tool-colour_calibration-control-black_and_white_balanced-promise = Scales the grey's three weights so they add up to 1, keeping the photo's brightness.
# The colour checker's settings, darktable's own and never in an edit, drawn disabled until
# the colour checker is built.
tool-colour_calibration-collapsible-calibrate_with_colour_checker = Calibrate with a colour checker
tool-colour_calibration-setting-chart-label = Chart
tool-colour_calibration-setting-chart-full = Colour checker chart
tool-colour_calibration-setting-chart-promise = The vendor and the type of your chart.
tool-colour_calibration-setting-chart-option-xrite_24_2000 = Xrite ColorChecker 24 pre-2014
tool-colour_calibration-setting-chart-option-xrite_24_2014 = Xrite/Calibrite ColorChecker 24 post-2014
tool-colour_calibration-setting-chart-option-spyder_24 = Datacolor SpyderCheckr 24 pre-2018
tool-colour_calibration-setting-chart-option-spyder_24_v2 = Datacolor SpyderCheckr 24 post-2018
tool-colour_calibration-setting-chart-option-spyder_48 = Datacolor SpyderCheckr 48 pre-2018
tool-colour_calibration-setting-chart-option-spyder_48_v2 = Datacolor SpyderCheckr 48 post-2018
tool-colour_calibration-setting-chart-option-spyder_photo = Datacolor SpyderCheckr Photo
tool-colour_calibration-setting-optimise_for-label = Optimise for
tool-colour_calibration-setting-optimise_for-full = Colours the colour checker favours
tool-colour_calibration-setting-optimise_for-promise = The colours the fit gets closest. Neutral colours give the lowest average ΔE, saturated colours the lowest maximum.
tool-colour_calibration-setting-optimise_for-option-none = None
tool-colour_calibration-setting-optimise_for-option-neutral = Neutral colours
tool-colour_calibration-setting-optimise_for-option-saturated = Saturated colours
tool-colour_calibration-setting-optimise_for-option-skin = Skin and soil colours
tool-colour_calibration-setting-optimise_for-option-foliage = Foliage colours
tool-colour_calibration-setting-optimise_for-option-sky = Sky and water colours
tool-colour_calibration-setting-optimise_for-option-average_delta_e = Average ΔE
tool-colour_calibration-setting-optimise_for-option-maximum_delta_e = Maximum ΔE
tool-colour_calibration-setting-patch_scale-label = Patch scale
tool-colour_calibration-setting-patch_scale-full = Colour checker patch scale
tool-colour_calibration-setting-patch_scale-promise = How much of each patch is read, from its centre: less where the chart's frame is loose or casts shadows.

## Tone equalizer (docs/tools/tone-equalizer.md): darktable's tone equalizer, its labels
## and tooltips in British English. A band's full name adds darktable's word for its tones;
## darktable gives a band no tooltip, so its promise says which tones it corrects.

tool-tone_equalizer-title = Tone Equalizer
    .search = tone equalizer|tone curve|tone mapping|relight|background light|shadows highlights
tool-tone_equalizer-description = Relights the scene: brightens or darkens areas by how bright they are, as if you had lit it differently. Reach for it to open shadows or hold back a bright sky.
tool-tone_equalizer-enable = Turn { tool-tone_equalizer-title } on or off
tool-tone_equalizer-collapsible-zones = Zones
tool-tone_equalizer-control-ev_minus_8-label = −8 EV
tool-tone_equalizer-control-ev_minus_8-full = −8 EV, blacks
tool-tone_equalizer-control-ev_minus_8-promise = Raises or lowers the tones in the −8 EV zone.
tool-tone_equalizer-control-ev_minus_7-label = −7 EV
tool-tone_equalizer-control-ev_minus_7-full = −7 EV, deep shadows
tool-tone_equalizer-control-ev_minus_7-promise = Raises or lowers the tones in the −7 EV zone.
tool-tone_equalizer-control-ev_minus_6-label = −6 EV
tool-tone_equalizer-control-ev_minus_6-full = −6 EV, shadows
tool-tone_equalizer-control-ev_minus_6-promise = Raises or lowers the tones in the −6 EV zone.
tool-tone_equalizer-control-ev_minus_5-label = −5 EV
tool-tone_equalizer-control-ev_minus_5-full = −5 EV, light shadows
tool-tone_equalizer-control-ev_minus_5-promise = Raises or lowers the tones in the −5 EV zone.
tool-tone_equalizer-control-ev_minus_4-label = −4 EV
tool-tone_equalizer-control-ev_minus_4-full = −4 EV, mid-tones
tool-tone_equalizer-control-ev_minus_4-promise = Raises or lowers the tones in the −4 EV zone.
tool-tone_equalizer-control-ev_minus_3-label = −3 EV
tool-tone_equalizer-control-ev_minus_3-full = −3 EV, dark highlights
tool-tone_equalizer-control-ev_minus_3-promise = Raises or lowers the tones in the −3 EV zone.
tool-tone_equalizer-control-ev_minus_2-label = −2 EV
tool-tone_equalizer-control-ev_minus_2-full = −2 EV, highlights
tool-tone_equalizer-control-ev_minus_2-promise = Raises or lowers the tones in the −2 EV zone.
tool-tone_equalizer-control-ev_minus_1-label = −1 EV
tool-tone_equalizer-control-ev_minus_1-full = −1 EV, whites
tool-tone_equalizer-control-ev_minus_1-promise = Raises or lowers the tones in the −1 EV zone.
tool-tone_equalizer-control-ev_0-label = +0 EV
tool-tone_equalizer-control-ev_0-full = +0 EV, speculars
tool-tone_equalizer-control-ev_0-promise = Raises or lowers the tones in the +0 EV zone and above.
tool-tone_equalizer-control-curve_smoothing-label = Curve smoothing
tool-tone_equalizer-control-curve_smoothing-full = Curve smoothing
tool-tone_equalizer-control-curve_smoothing-promise = Positive values give more progressive tone transitions, but the curve might oscillate in some settings. Negative values avoid oscillations and behave more robustly, but may give abrupt tone transitions and damage local contrast.
tool-tone_equalizer-control-zone_shift-label = Zone shift
tool-tone_equalizer-control-zone_shift-full = Zone shift
tool-tone_equalizer-control-zone_shift-promise = Slides the zones along the bands (darktable: mask exposure compensation). Use it so the bands you have reach the tones you want to change.
tool-tone_equalizer-control-zone_spread-label = Zone spread
tool-tone_equalizer-control-zone_spread-full = Zone spread
tool-tone_equalizer-control-zone_spread-promise = Spreads the zones over more bands, or gathers them: it counters the filter's averaging and widens the zones' contrast around −4 EV (darktable: mask contrast compensation). Acts with Full and Full, guided only.
tool-tone_equalizer-control-brightness_from-label = Brightness from
tool-tone_equalizer-control-brightness_from-full = Brightness from
tool-tone_equalizer-control-brightness_from-promise = How a pixel's brightness is measured to place it in a zone: choose the one that gives the most contrast between the areas to lighten and the areas to darken (darktable: luminance estimator).
tool-tone_equalizer-control-brightness_from-option-rgb_average = RGB average
tool-tone_equalizer-control-brightness_from-option-hsl_lightness = HSL lightness
tool-tone_equalizer-control-brightness_from-option-hsv_value_rgb_max = HSV value / RGB max
tool-tone_equalizer-control-brightness_from-option-rgb_sum = RGB sum
tool-tone_equalizer-control-brightness_from-option-rgb_euclidean_norm = RGB euclidean norm
tool-tone_equalizer-control-brightness_from-option-rgb_power_norm = RGB power norm
tool-tone_equalizer-control-brightness_from-option-rgb_geometric_mean = RGB geometric mean
tool-tone_equalizer-control-preserve_details-label = Preserve details
tool-tone_equalizer-control-preserve_details-full = Preserve details
tool-tone_equalizer-control-preserve_details-promise = Off affects global and local contrast, safe if you only add contrast. Full, guided affects only global contrast and tries to preserve local contrast; Half, guided is a geometric mean of Off and Full, guided. Full, the exposure-independent guided filter (EIGF), smooths shadows and highlights the same way, where the guided filter smooths the highlights less; Half is a geometric mean of Off and Full (darktable: preserve details; Half is averaged EIGF, Full is EIGF).
tool-tone_equalizer-control-preserve_details-option-off = Off
tool-tone_equalizer-control-preserve_details-option-half_guided = Half, guided
tool-tone_equalizer-control-preserve_details-option-full_guided = Full, guided
tool-tone_equalizer-control-preserve_details-option-half = Half
tool-tone_equalizer-control-preserve_details-option-full = Full
tool-tone_equalizer-control-smoothing_passes-label = Smoothing passes
tool-tone_equalizer-control-smoothing_passes-full = Smoothing passes
tool-tone_equalizer-control-smoothing_passes-promise = How many times the filter runs: more passes diffuse its edges, at the expense of speed (darktable: filter diffusion).
tool-tone_equalizer-control-smoothing_size-label = Smoothing size
tool-tone_equalizer-control-smoothing_size-full = Smoothing size
tool-tone_equalizer-control-smoothing_size-promise = Diameter of the blur, in percent of the image's largest side (darktable: smoothing diameter).
tool-tone_equalizer-control-follow_edges-label = Follow edges
tool-tone_equalizer-control-follow_edges-full = Follow edges
tool-tone_equalizer-control-follow_edges-promise = How closely the zones follow edges: higher values follow them more closely but may void the smoothing; lower values give smoother gradients and better smoothing but may lead to inaccurate edges and halos (darktable: edges refinement/feathering).
tool-tone_equalizer-control-zone_steps-label = Zone steps
tool-tone_equalizer-control-zone_steps-full = Zone steps
tool-tone_equalizer-control-zone_steps-promise = 0 turns the steps off. Higher values posterise the zones into steps, helping the filter produce piecewise smooth areas with high Follow edges values (darktable: mask quantisation).
tool-tone_equalizer-action-fit_zones-label = Fit zones
tool-tone_equalizer-action-fit_zones-full = Fit zones
tool-tone_equalizer-action-fit_zones-promise = Fits the zones to the bands: sets Zone shift, then Zone spread, from the photo (darktable: the two auto-adjust wands).
tool-tone_equalizer-action-fit_zone_shift-label = Fit zone shift
tool-tone_equalizer-action-fit_zone_shift-full = Fit zone shift
tool-tone_equalizer-action-fit_zone_shift-promise = Sets Zone shift from the photo so the zones sit in the middle of the bands (darktable: auto-adjust the average exposure).
tool-tone_equalizer-action-fit_zone_spread-label = Fit zone spread
tool-tone_equalizer-action-fit_zone_spread-full = Fit zone spread
tool-tone_equalizer-action-fit_zone_spread-promise = Sets Zone spread from the photo so the zones fill the bands (darktable: auto-adjust the contrast).
tool-tone_equalizer-view-zones-label = Show zones
tool-tone_equalizer-view-zones-full = Show zones
tool-tone_equalizer-view-zones-promise = Shows the zones on the photo in place of the render (darktable: display exposure mask).
tool-tone_equalizer-view-zones-shown = { tool-tone_equalizer-title }: zones
tool-tone_equalizer-cursor-adjust_on_the_photo = Adjust on the photo
tool-tone_equalizer-cursor-adjust_on_the_photo-how = Point at a tone to see it on the graph; scroll to raise or lower the tones under the pointer. Click to fix a tone, then ↑ ↓ raise or lower it. Esc ends it.
tool-tone_equalizer-readout-zone-ev = Zone { SIGNED($number, minimumFractionDigits: 1, maximumFractionDigits: 1) } EV
tool-tone_equalizer-readout-zone-ev-promise = The zone under the pointer on the graph or the photo, or at the point a click fixed.
tool-tone_equalizer-readout-zone-none = Zone –
tool-tone_equalizer-readout-zone-none-promise = Point at the graph, or at the photo with Adjust on the photo on, to read a zone.
tool-tone_equalizer-readout-change-ev = Change { SIGNED($number, minimumFractionDigits: 2, maximumFractionDigits: 2) } EV
tool-tone_equalizer-readout-change-ev-promise = How far the bands raise or lower the tones in that zone.
tool-tone_equalizer-readout-change-none = Change –
tool-tone_equalizer-readout-change-none-promise = Point at the graph, or at the photo with Adjust on the photo on, to read how far the bands change the tones there.
# Adjust on the photo's words on the photo, beside its cursor and a fixed tone: the zone read there.
tool-tone_equalizer-mark-zone = { SIGNED($zone, minimumFractionDigits: 1, maximumFractionDigits: 1) } EV
# The same with nothing read there, darktable's "? EV".
tool-tone_equalizer-mark-none = –

## Colour balance (docs/tools/colour-balance.md): darktable's color balance rgb as a page of
## Apertrust's own, its labels and tooltips in British English. A full name says which group a
## short label is in, as darktable's shortcuts do.

tool-colour_balance-title = Colour Balance
    .search = color balance rgb|colour balance rgb|offset power slope|cdl|color grading|colour grading|contrast|hue|vibrance|saturation
tool-colour_balance-description = Colour grading: shifts the colour of the shadows, mid-tones and highlights separately, each picked out by its zone. Reach for it to give a photo its colour mood.
tool-colour_balance-enable = Turn { tool-colour_balance-title } on or off
tool-colour_balance-tab-master = Master
tool-colour_balance-tab-colour_grading = Colour grading
tool-colour_balance-collapsible-by_tone = By tone
tool-colour_balance-group-chroma = Chroma
tool-colour_balance-group-saturation = Saturation
tool-colour_balance-group-brightness = Brightness
tool-colour_balance-collapsible-hue_shift_and_contrast = Hue shift and contrast
tool-colour_balance-group-global = Global
tool-colour_balance-group-shadows = Shadows
tool-colour_balance-group-mid_tones = Mid-tones
tool-colour_balance-group-highlights = Highlights
tool-colour_balance-collapsible-tonal_ranges = Tonal ranges
tool-colour_balance-group-white_and_pivot = White and pivot
tool-colour_balance-control-vibrance-label = Vibrance
tool-colour_balance-control-vibrance-full = Vibrance
tool-colour_balance-control-vibrance-promise = Increases colourfulness mostly on low-chroma colours (darktable: global vibrance).
tool-colour_balance-control-chroma-label = Chroma
tool-colour_balance-control-chroma-full = Chroma
tool-colour_balance-control-chroma-promise = Increases colourfulness at the same luminance, across the whole photo (darktable: global chroma).
tool-colour_balance-control-saturation-label = Saturation
tool-colour_balance-control-saturation-full = Saturation
tool-colour_balance-control-saturation-promise = Adds or removes saturation by an absolute amount, across the whole photo (darktable: global saturation).
tool-colour_balance-control-brightness-label = Brightness
tool-colour_balance-control-brightness-full = Brightness
tool-colour_balance-control-brightness-promise = Brighter or darker, each colour keeping its saturation (darktable: global brilliance).
tool-colour_balance-control-chroma_shadows-label = Shadows
tool-colour_balance-control-chroma_shadows-full = Chroma in shadows
tool-colour_balance-control-chroma_shadows-promise = Increases colourfulness at the same luminance, mostly in the shadows (darktable: shadows of linear chroma grading).
tool-colour_balance-control-chroma_mid_tones-label = Mid-tones
tool-colour_balance-control-chroma_mid_tones-full = Chroma in mid-tones
tool-colour_balance-control-chroma_mid_tones-promise = Increases colourfulness at the same luminance, mostly in the mid-tones (darktable: mid-tones of linear chroma grading).
tool-colour_balance-control-chroma_highlights-label = Highlights
tool-colour_balance-control-chroma_highlights-full = Chroma in highlights
tool-colour_balance-control-chroma_highlights-promise = Increases colourfulness at the same luminance, mostly in the highlights (darktable: highlights of linear chroma grading).
tool-colour_balance-control-saturation_shadows-label = Shadows
tool-colour_balance-control-saturation_shadows-full = Saturation in shadows
tool-colour_balance-control-saturation_shadows-promise = Increases or decreases saturation in proportion to each pixel's own, mostly in the shadows (darktable: shadows of perceptual saturation grading).
tool-colour_balance-control-saturation_mid_tones-label = Mid-tones
tool-colour_balance-control-saturation_mid_tones-full = Saturation in mid-tones
tool-colour_balance-control-saturation_mid_tones-promise = Increases or decreases saturation in proportion to each pixel's own, mostly in the mid-tones (darktable: mid-tones of perceptual saturation grading).
tool-colour_balance-control-saturation_highlights-label = Highlights
tool-colour_balance-control-saturation_highlights-full = Saturation in highlights
tool-colour_balance-control-saturation_highlights-promise = Increases or decreases saturation in proportion to each pixel's own, mostly in the highlights (darktable: highlights of perceptual saturation grading).
tool-colour_balance-control-brightness_shadows-label = Shadows
tool-colour_balance-control-brightness_shadows-full = Brightness in shadows
tool-colour_balance-control-brightness_shadows-promise = Brightens or darkens in proportion to each pixel's own brightness, mostly in the shadows (darktable: shadows of perceptual brilliance grading).
tool-colour_balance-control-brightness_mid_tones-label = Mid-tones
tool-colour_balance-control-brightness_mid_tones-full = Brightness in mid-tones
tool-colour_balance-control-brightness_mid_tones-promise = Brightens or darkens in proportion to each pixel's own brightness, mostly in the mid-tones (darktable: mid-tones of perceptual brilliance grading).
tool-colour_balance-control-brightness_highlights-label = Highlights
tool-colour_balance-control-brightness_highlights-full = Brightness in highlights
tool-colour_balance-control-brightness_highlights-promise = Brightens or darkens in proportion to each pixel's own brightness, mostly in the highlights (darktable: highlights of perceptual brilliance grading).
tool-colour_balance-control-hue_shift-label = Hue shift
tool-colour_balance-control-hue_shift-full = Hue shift
tool-colour_balance-control-hue_shift-promise = Rotates all hues by an angle, at the same luminance.
tool-colour_balance-control-contrast-label = Contrast
tool-colour_balance-control-contrast-full = Contrast
tool-colour_balance-control-contrast-promise = Increases the contrast at constant chromaticity.
tool-colour_balance-control-global_luminance-label = Luminance
tool-colour_balance-control-global_luminance-full = Global luminance
tool-colour_balance-control-global_luminance-promise = Brightens or darkens every tone by the same amount (darktable: global offset luminance).
tool-colour_balance-control-global_hue-label = Hue
tool-colour_balance-control-global_hue-full = Global hue
tool-colour_balance-control-global_hue-promise = Hue of the colour added to every tone (darktable: global offset hue).
tool-colour_balance-control-global_chroma-label = Chroma
tool-colour_balance-control-global_chroma-full = Global chroma
tool-colour_balance-control-global_chroma-promise = How strongly that colour is added to every tone (darktable: global offset chroma).
tool-colour_balance-control-shadows_luminance-label = Luminance
tool-colour_balance-control-shadows_luminance-full = Shadows luminance
tool-colour_balance-control-shadows_luminance-promise = Lifts or lowers the shadows (darktable: shadows lift luminance).
tool-colour_balance-control-shadows_hue-label = Hue
tool-colour_balance-control-shadows_hue-full = Shadows hue
tool-colour_balance-control-shadows_hue-promise = Hue of the colour added to the shadows (darktable: shadows lift hue).
tool-colour_balance-control-shadows_chroma-label = Chroma
tool-colour_balance-control-shadows_chroma-full = Shadows chroma
tool-colour_balance-control-shadows_chroma-promise = How strongly that colour is added to the shadows (darktable: shadows lift chroma).
tool-colour_balance-control-mid_tones_luminance-label = Luminance
tool-colour_balance-control-mid_tones_luminance-full = Mid-tones luminance
tool-colour_balance-control-mid_tones_luminance-promise = Brightens or darkens the mid-tones (darktable: power luminance).
tool-colour_balance-control-mid_tones_hue-label = Hue
tool-colour_balance-control-mid_tones_hue-full = Mid-tones hue
tool-colour_balance-control-mid_tones_hue-promise = Hue of the colour added to the mid-tones (darktable: power hue).
tool-colour_balance-control-mid_tones_chroma-label = Chroma
tool-colour_balance-control-mid_tones_chroma-full = Mid-tones chroma
tool-colour_balance-control-mid_tones_chroma-promise = How strongly that colour is added to the mid-tones (darktable: power chroma).
tool-colour_balance-control-highlights_luminance-label = Luminance
tool-colour_balance-control-highlights_luminance-full = Highlights luminance
tool-colour_balance-control-highlights_luminance-promise = Raises or lowers the highlights (darktable: highlights gain luminance).
tool-colour_balance-control-highlights_hue-label = Hue
tool-colour_balance-control-highlights_hue-full = Highlights hue
tool-colour_balance-control-highlights_hue-promise = Hue of the colour added to the highlights (darktable: highlights gain hue).
tool-colour_balance-control-highlights_chroma-label = Chroma
tool-colour_balance-control-highlights_chroma-full = Highlights chroma
tool-colour_balance-control-highlights_chroma-promise = How strongly that colour is added to the highlights (darktable: highlights gain chroma).
tool-colour_balance-control-saturation_formula-label = Saturation formula
tool-colour_balance-control-saturation_formula-full = Saturation formula
tool-colour_balance-control-saturation_formula-promise = Chooses the colour space saturation is measured in (darktable: saturation formula; UCS 22 is darktable UCS (2022)).
tool-colour_balance-control-saturation_formula-option-jzazbz = JzAzBz (2021)
tool-colour_balance-control-saturation_formula-option-ucs_22 = UCS 22
tool-colour_balance-control-shadows_fall_off-label = Shadows fall-off
tool-colour_balance-control-shadows_fall_off-full = Shadows fall-off
tool-colour_balance-control-shadows_fall_off-promise = How sharply the shadows zone falls away over the whole tonal range: higher values keep it to the darker tones (darktable: shadows fall-off).
tool-colour_balance-control-mid_tones_centre-label = Mid-tones centre
tool-colour_balance-control-mid_tones_centre-full = Mid-tones centre
tool-colour_balance-control-mid_tones_centre-promise = Where the mid-tones zone sits between black and white, the shadows and highlights zones falling away on either side of it (darktable: mask middle-gray fulcrum).
tool-colour_balance-control-highlights_fall_off-label = Highlights fall-off
tool-colour_balance-control-highlights_fall_off-full = Highlights fall-off
tool-colour_balance-control-highlights_fall_off-promise = How sharply the highlights zone falls away over the whole tonal range: higher values keep it to the lighter tones (darktable: highlights fall-off).
tool-colour_balance-view-shadows-label = Show shadows
tool-colour_balance-view-shadows-full = Show shadows
tool-colour_balance-view-shadows-promise = Shows the shadows zone on the photo: the photo where the shadows' rows act, a checkerboard where they do not (darktable: display shadows mask).
tool-colour_balance-view-shadows-shown = { tool-colour_balance-title }: shadows
tool-colour_balance-view-mid_tones-label = Show mid-tones
tool-colour_balance-view-mid_tones-full = Show mid-tones
tool-colour_balance-view-mid_tones-promise = Shows the mid-tones zone on the photo: the photo where the mid-tones' rows act, a checkerboard where they do not (darktable: display mid-tones mask).
tool-colour_balance-view-mid_tones-shown = { tool-colour_balance-title }: mid-tones
tool-colour_balance-view-highlights-label = Show highlights
tool-colour_balance-view-highlights-full = Show highlights
tool-colour_balance-view-highlights-promise = Shows the highlights zone on the photo: the photo where the highlights' rows act, a checkerboard where they do not (darktable: display highlights mask).
tool-colour_balance-view-highlights-shown = { tool-colour_balance-title }: highlights
tool-colour_balance-control-white_point-label = White point
tool-colour_balance-control-white_point-full = White point
tool-colour_balance-control-white_point-promise = The brightness, in EV, taken as white when saturation and brightness are worked out: set it to the brightest tone worth keeping (darktable: white fulcrum).
tool-colour_balance-control-contrast_pivot-label = Contrast pivot
tool-colour_balance-control-contrast_pivot-full = Contrast pivot
tool-colour_balance-control-contrast_pivot-promise = The grey that Contrast leaves unchanged, as a percentage of white (darktable: contrast gray fulcrum).
tool-colour_balance-picker-global_hue-full = Global hue: pick from the photo
tool-colour_balance-picker-global_hue-promise = Picks the colour opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.
tool-colour_balance-picker-shadows_hue-full = Shadows hue: pick from the photo
tool-colour_balance-picker-shadows_hue-promise = Picks the colour opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.
tool-colour_balance-picker-mid_tones_hue-full = Mid-tones hue: pick from the photo
tool-colour_balance-picker-mid_tones_hue-promise = Picks the colour opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.
tool-colour_balance-picker-highlights_hue-full = Highlights hue: pick from the photo
tool-colour_balance-picker-highlights_hue-promise = Picks the colour opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.
tool-colour_balance-picker-white_point-full = White point: pick from the photo
tool-colour_balance-picker-white_point-promise = Pick colour from the photo
tool-colour_balance-picker-contrast_pivot-full = Contrast pivot: pick from the photo
tool-colour_balance-picker-contrast_pivot-promise = Pick colour from the photo
tool-colour_balance-picker-fit_white_point-label = Fit white point
tool-colour_balance-picker-fit_white_point-full = Fit white point
tool-colour_balance-picker-fit_white_point-promise = Sets White point from the photo's brightest area (darktable: the white fulcrum's picker over the whole image).
tool-colour_balance-cursor-global_hue-how = Click an area, or drag one
tool-colour_balance-cursor-shadows_hue-how = Click an area, or drag one
tool-colour_balance-cursor-mid_tones_hue-how = Click an area, or drag one
tool-colour_balance-cursor-highlights_hue-how = Click an area, or drag one

## Curves (docs/tools/curves.md): darktable's rgb curve on five tabs applied at once,
## its labels and tooltips in British English. A full name says which tab a short label
## is on.

tool-curves-title = Curves
    .search = rgb curve|tone curve|curve|contrast
tool-curves-description = Reshapes the photo’s tones and colours with curves, brightening or darkening any range of them. Reach for it to fine-tune contrast or tint a range of tones.
tool-curves-enable = Turn { tool-curves-title } on or off
tool-curves-tab-luma = Luma
tool-curves-tab-rgb = RGB
tool-curves-tab-red = Red
tool-curves-tab-green = Green
tool-curves-tab-blue = Blue
tool-curves-collapsible-options = Options
tool-curves-control-luma-label = Luma
# A curve's name for screen readers.
tool-curves-control-luma-full = Curves, Luma
tool-curves-control-luma-promise = Moves each tone to the height you draw it at. Keeps colours. A straight line = untouched.
tool-curves-control-rgb-label = RGB
tool-curves-control-rgb-full = Curves, RGB
tool-curves-control-rgb-promise = Moves the red, green and blue of each pixel alike to the height you draw them at. A straight line = untouched.
tool-curves-control-red-label = Red
tool-curves-control-red-full = Curves, Red
tool-curves-control-red-promise = Moves each pixel’s red to the height you draw it at. A straight line = untouched.
tool-curves-control-green-label = Green
tool-curves-control-green-full = Curves, Green
tool-curves-control-green-promise = Moves each pixel’s green to the height you draw it at. A straight line = untouched.
tool-curves-control-blue-label = Blue
tool-curves-control-blue-full = Curves, Blue
tool-curves-control-blue-promise = Moves each pixel’s blue to the height you draw it at. A straight line = untouched.
tool-curves-control-luma_curve_shape-label = Curve shape
tool-curves-control-luma_curve_shape-full = Luma curve shape
tool-curves-control-luma_curve_shape-promise = How the curve bends between its points (darktable: interpolation method).
tool-curves-control-luma_curve_shape-option-smooth = Smooth
tool-curves-control-luma_curve_shape-option-balanced = Balanced
tool-curves-control-luma_curve_shape-option-no_overshoot = No overshoot
tool-curves-control-rgb_curve_shape-label = Curve shape
tool-curves-control-rgb_curve_shape-full = RGB curve shape
tool-curves-control-rgb_curve_shape-promise = How the curve bends between its points (darktable: interpolation method).
tool-curves-control-rgb_curve_shape-option-smooth = Smooth
tool-curves-control-rgb_curve_shape-option-balanced = Balanced
tool-curves-control-rgb_curve_shape-option-no_overshoot = No overshoot
tool-curves-control-red_curve_shape-label = Curve shape
tool-curves-control-red_curve_shape-full = Red curve shape
tool-curves-control-red_curve_shape-promise = How the curve bends between its points (darktable: interpolation method).
tool-curves-control-red_curve_shape-option-smooth = Smooth
tool-curves-control-red_curve_shape-option-balanced = Balanced
tool-curves-control-red_curve_shape-option-no_overshoot = No overshoot
tool-curves-control-green_curve_shape-label = Curve shape
tool-curves-control-green_curve_shape-full = Green curve shape
tool-curves-control-green_curve_shape-promise = How the curve bends between its points (darktable: interpolation method).
tool-curves-control-green_curve_shape-option-smooth = Smooth
tool-curves-control-green_curve_shape-option-balanced = Balanced
tool-curves-control-green_curve_shape-option-no_overshoot = No overshoot
tool-curves-control-blue_curve_shape-label = Curve shape
tool-curves-control-blue_curve_shape-full = Blue curve shape
tool-curves-control-blue_curve_shape-promise = How the curve bends between its points (darktable: interpolation method).
tool-curves-control-blue_curve_shape-option-smooth = Smooth
tool-curves-control-blue_curve_shape-option-balanced = Balanced
tool-curves-control-blue_curve_shape-option-no_overshoot = No overshoot
tool-curves-control-luma_middle_grey_in_centre-label = Middle grey in the centre
tool-curves-control-luma_middle_grey_in_centre-full = Luma middle grey in the centre
tool-curves-control-luma_middle_grey_in_centre-promise = Scales the curve so middle grey sits at its centre; the photo stays as it is (darktable: compensate middle gray).
tool-curves-control-rgb_middle_grey_in_centre-label = Middle grey in the centre
tool-curves-control-rgb_middle_grey_in_centre-full = RGB middle grey in the centre
tool-curves-control-rgb_middle_grey_in_centre-promise = Scales the curve so middle grey sits at its centre; the photo stays as it is (darktable: compensate middle gray).
tool-curves-control-channels_middle_grey_in_centre-label = Middle grey in the centre
tool-curves-control-channels_middle_grey_in_centre-full = Channels’ middle grey in the centre
tool-curves-control-channels_middle_grey_in_centre-promise = Scales the red, green and blue curves so middle grey sits at their centre; the photo stays as it is (darktable: compensate middle gray).
tool-curves-control-works_on-label = Works on
tool-curves-control-works_on-full = Works on
tool-curves-control-works_on-promise = What the tool works on: the light the camera captured, before Dynamic Range, or the final tones you see, after it.
tool-curves-control-works_on-option-captured_light = Captured light
tool-curves-control-works_on-option-captured_light-promise = Before Dynamic Range, on the light as captured; highlights above the graph’s top continue the curve. As darktable places rgb curve.
tool-curves-control-works_on-option-final_tones = Final tones
tool-curves-control-works_on-option-final_tones-promise = After Dynamic Range, on the tones the screen shows; the histogram then resembles Scopes’.
tool-curves-control-preserve_colours-label = Preserve colours
tool-curves-control-preserve_colours-full = Preserve colours in the Luma curve
tool-curves-control-preserve_colours-promise = What the Luma curve acts on in each pixel, scaling its three channels alike so its colour stays.
tool-curves-control-preserve_colours-option-luminance = Luminance
tool-curves-control-preserve_colours-option-max_rgb = Max RGB
tool-curves-control-preserve_colours-option-average_rgb = Average RGB
tool-curves-control-preserve_colours-option-sum_rgb = Sum RGB
tool-curves-control-preserve_colours-option-norm_rgb = Norm RGB
tool-curves-control-preserve_colours-option-basic_power = Basic power
# The pickers under the curve (docs/tools/curves.md, Under the curve): darktable's "show
# color" picker's two modes, icons only, each selecting the curve's point at the tone
# picked, or adding one there.
tool-curves-picker-point-label = Point
tool-curves-picker-point-full = Pick a point
tool-curves-picker-point-promise = Finds a spot’s tone on the curve and selects the point there, adding one where there is none
tool-curves-picker-point-what = Click a spot to find its tone on the curve.
tool-curves-picker-point-what-touch = Tap a spot to find its tone on the curve.
tool-curves-picker-area-label = Area
tool-curves-picker-area-full = Pick an area
tool-curves-picker-area-promise = Shades an area’s tones on the curve and selects the point at their average, adding one where there is none

## Levels (docs/tools/levels.md): darktable's rgb levels on four tabs applied at once,
## its labels and tooltips in British English. A full name says which tab a short label
## is on.

tool-levels-title = Levels
    .search = rgb levels|levels|black point|white point|contrast
tool-levels-description = Sets where black, middle grey and white fall, stretching the photo’s tones or shifting its mid-tones, on luminance or on each colour channel. Reach for it to bring a flat photo to life or to correct a colour cast.
tool-levels-enable = Turn { tool-levels-title } on or off
tool-levels-tab-luma = Luma
tool-levels-tab-red = Red
tool-levels-tab-green = Green
tool-levels-tab-blue = Blue
tool-levels-control-luma_black-label = Black
tool-levels-control-luma_black-full = Luma black
tool-levels-control-luma_black-promise = The tone that becomes black; anything darker turns black too. Keeps colours (darktable: black).
tool-levels-control-luma_grey-label = Grey
tool-levels-control-luma_grey-full = Luma grey
tool-levels-control-luma_grey-promise = The tone that becomes middle grey: lower brightens the mid-tones, higher darkens them (darktable: gray).
tool-levels-control-luma_white-label = White
tool-levels-control-luma_white-full = Luma white
tool-levels-control-luma_white-promise = The tone that becomes white. Keeps colours (darktable: white).
tool-levels-control-red_black-label = Black
tool-levels-control-red_black-full = Red black
tool-levels-control-red_black-promise = The red that becomes none; any less turns to none too (darktable: black).
tool-levels-control-red_grey-label = Grey
tool-levels-control-red_grey-full = Red grey
tool-levels-control-red_grey-promise = The red that becomes middle grey’s: lower brightens the red in the mid-tones, higher darkens it (darktable: gray).
tool-levels-control-red_white-label = White
tool-levels-control-red_white-full = Red white
tool-levels-control-red_white-promise = The red that becomes full red (darktable: white).
tool-levels-control-green_black-label = Black
tool-levels-control-green_black-full = Green black
tool-levels-control-green_black-promise = The green that becomes none; any less turns to none too (darktable: black).
tool-levels-control-green_grey-label = Grey
tool-levels-control-green_grey-full = Green grey
tool-levels-control-green_grey-promise = The green that becomes middle grey’s: lower brightens the green in the mid-tones, higher darkens it (darktable: gray).
tool-levels-control-green_white-label = White
tool-levels-control-green_white-full = Green white
tool-levels-control-green_white-promise = The green that becomes full green (darktable: white).
tool-levels-control-blue_black-label = Black
tool-levels-control-blue_black-full = Blue black
tool-levels-control-blue_black-promise = The blue that becomes none; any less turns to none too (darktable: black).
tool-levels-control-blue_grey-label = Grey
tool-levels-control-blue_grey-full = Blue grey
tool-levels-control-blue_grey-promise = The blue that becomes middle grey’s: lower brightens the blue in the mid-tones, higher darkens it (darktable: gray).
tool-levels-control-blue_white-label = White
tool-levels-control-blue_white-full = Blue white
tool-levels-control-blue_white-promise = The blue that becomes full blue (darktable: white).
tool-levels-control-preserve_colours-label = Preserve colours
tool-levels-control-preserve_colours-full = Preserve colours in the Luma levels
tool-levels-control-preserve_colours-promise = What the Luma levels act on in each pixel, scaling its three channels alike so its colour stays (darktable: preserve colors).
tool-levels-control-preserve_colours-option-none = None
tool-levels-control-preserve_colours-option-luminance = Luminance
tool-levels-control-preserve_colours-option-max_rgb = Max RGB
tool-levels-control-preserve_colours-option-average_rgb = Average RGB
tool-levels-control-preserve_colours-option-sum_rgb = Sum RGB
tool-levels-control-preserve_colours-option-norm_rgb = Norm RGB
tool-levels-control-preserve_colours-option-basic_power = Basic power
tool-levels-collapsible-options = Options
tool-levels-control-works_on-label = Works on
tool-levels-control-works_on-full = Works on
tool-levels-control-works_on-promise = What the tool works on: the light the camera captured, before Dynamic Range, or the final tones you see, after it.
tool-levels-control-works_on-option-captured_light = Captured light
tool-levels-control-works_on-option-captured_light-promise = Before Dynamic Range, on the light as captured; highlights above the graph’s top continue the curve. As darktable places rgb levels.
tool-levels-control-works_on-option-final_tones = Final tones
tool-levels-control-works_on-option-final_tones-promise = After Dynamic Range, on the tones the screen shows; the histogram then resembles Scopes’.
# The pickers under the graph (docs/tools/levels.md, The pickers): darktable's three point
# pickers and its auto levels, each reading the shown tab's channel, luminance on Luma.
tool-levels-group-fit_to_photo = Fit to photo
tool-levels-picker-black-label = Black
tool-levels-picker-black-full = Pick black
tool-levels-picker-black-promise = Sets black from a spot of the photo, in the shown tab’s channel (darktable: pick black point from image).
tool-levels-picker-black-what = Click a spot to make its tone black.
tool-levels-picker-black-what-touch = Tap a spot to make its tone black.
tool-levels-picker-grey-label = Grey
tool-levels-picker-grey-full = Pick grey
tool-levels-picker-grey-promise = Sets middle grey from a spot of the photo, in the shown tab’s channel (darktable: pick medium gray point from image).
tool-levels-picker-grey-what = Click a spot to make its tone middle grey.
tool-levels-picker-grey-what-touch = Tap a spot to make its tone middle grey.
tool-levels-picker-white-label = White
tool-levels-picker-white-full = Pick white
tool-levels-picker-white-promise = Sets white from a spot of the photo, in the shown tab’s channel (darktable: pick white point from image).
tool-levels-picker-white-what = Click a spot to make its tone white.
tool-levels-picker-white-what-touch = Tap a spot to make its tone white.
tool-levels-picker-fit_area-label = Fit to an area
tool-levels-picker-fit_area-full = Fit to an area
tool-levels-picker-fit_area-promise = Sets black and white to the darkest and brightest tones of an area you draw, and grey halfway, in the shown tab’s channel. Right-click or Esc to stop (darktable: auto region).
tool-levels-picker-whole_photo-label = Whole photo
tool-levels-picker-whole_photo-full = Fit to the whole photo
tool-levels-picker-whole_photo-promise = Sets black and white to the photo’s darkest and brightest tones, and grey halfway, in the shown tab’s channel (darktable: auto levels).

## Haze removal (docs/tools/haze-removal.md): darktable's haze removal, its labels and
## tooltips in British English.

tool-haze_removal-title = Haze Removal
    .search = haze removal|dehaze|defog|smoke|smog
tool-haze_removal-description = Removes haze and fog, bringing back contrast and colour in distant parts of the scene. Reach for it on landscapes that look washed out.
tool-haze_removal-enable = Turn { tool-haze_removal-title } on or off
tool-haze_removal-control-strength-label = Strength
tool-haze_removal-control-strength-full = Strength
tool-haze_removal-control-strength-promise = Amount of haze reduction.
tool-haze_removal-control-distance-label = Distance
tool-haze_removal-control-distance-full = Distance
tool-haze_removal-control-distance-promise = Limit haze removal up to a specific spatial depth.

## Colour equalizer (docs/tools/colour-equalizer.md): darktable's color equalizer, its
## labels and tooltips in British English. A full name says which tab a short label is
## on, as darktable's shortcuts do.

tool-colour_equalizer-title = Colour Equalizer
    .search = color equalizer|color zones|hsl
tool-colour_equalizer-description = Changes the hue, saturation and lightness of each range of hues on its own. Reach for it to turn greens towards yellow, deepen blues or brighten skin.
tool-colour_equalizer-enable = Turn { tool-colour_equalizer-title } on or off
tool-colour_equalizer-tab-hue = Hue
tool-colour_equalizer-tab-saturation = Saturation
tool-colour_equalizer-tab-lightness = Lightness
tool-colour_equalizer-collapsible-options = Options
tool-colour_equalizer-control-red_hue-label = Red
tool-colour_equalizer-control-red_hue-full = Red hue
tool-colour_equalizer-control-red_hue-promise = Turns the hue of red tones.
tool-colour_equalizer-control-orange_hue-label = Orange
tool-colour_equalizer-control-orange_hue-full = Orange hue
tool-colour_equalizer-control-orange_hue-promise = Turns the hue of orange tones.
tool-colour_equalizer-control-yellow_hue-label = Yellow
tool-colour_equalizer-control-yellow_hue-full = Yellow hue
tool-colour_equalizer-control-yellow_hue-promise = Turns the hue of yellow tones.
tool-colour_equalizer-control-green_hue-label = Green
tool-colour_equalizer-control-green_hue-full = Green hue
tool-colour_equalizer-control-green_hue-promise = Turns the hue of green tones.
tool-colour_equalizer-control-cyan_hue-label = Cyan
tool-colour_equalizer-control-cyan_hue-full = Cyan hue
tool-colour_equalizer-control-cyan_hue-promise = Turns the hue of cyan tones.
tool-colour_equalizer-control-blue_hue-label = Blue
tool-colour_equalizer-control-blue_hue-full = Blue hue
tool-colour_equalizer-control-blue_hue-promise = Turns the hue of blue tones.
tool-colour_equalizer-control-purple_hue-label = Purple
tool-colour_equalizer-control-purple_hue-full = Purple hue
tool-colour_equalizer-control-purple_hue-promise = Turns the hue of purple tones (darktable: lavender).
tool-colour_equalizer-control-magenta_hue-label = Magenta
tool-colour_equalizer-control-magenta_hue-full = Magenta hue
tool-colour_equalizer-control-magenta_hue-promise = Turns the hue of magenta tones.
tool-colour_equalizer-control-red_saturation-label = Red
tool-colour_equalizer-control-red_saturation-full = Red saturation
tool-colour_equalizer-control-red_saturation-promise = Changes the saturation of red tones.
tool-colour_equalizer-control-orange_saturation-label = Orange
tool-colour_equalizer-control-orange_saturation-full = Orange saturation
tool-colour_equalizer-control-orange_saturation-promise = Changes the saturation of orange tones.
tool-colour_equalizer-control-yellow_saturation-label = Yellow
tool-colour_equalizer-control-yellow_saturation-full = Yellow saturation
tool-colour_equalizer-control-yellow_saturation-promise = Changes the saturation of yellow tones.
tool-colour_equalizer-control-green_saturation-label = Green
tool-colour_equalizer-control-green_saturation-full = Green saturation
tool-colour_equalizer-control-green_saturation-promise = Changes the saturation of green tones.
tool-colour_equalizer-control-cyan_saturation-label = Cyan
tool-colour_equalizer-control-cyan_saturation-full = Cyan saturation
tool-colour_equalizer-control-cyan_saturation-promise = Changes the saturation of cyan tones.
tool-colour_equalizer-control-blue_saturation-label = Blue
tool-colour_equalizer-control-blue_saturation-full = Blue saturation
tool-colour_equalizer-control-blue_saturation-promise = Changes the saturation of blue tones.
tool-colour_equalizer-control-purple_saturation-label = Purple
tool-colour_equalizer-control-purple_saturation-full = Purple saturation
tool-colour_equalizer-control-purple_saturation-promise = Changes the saturation of purple tones (darktable: lavender).
tool-colour_equalizer-control-magenta_saturation-label = Magenta
tool-colour_equalizer-control-magenta_saturation-full = Magenta saturation
tool-colour_equalizer-control-magenta_saturation-promise = Changes the saturation of magenta tones.
tool-colour_equalizer-control-red_lightness-label = Red
tool-colour_equalizer-control-red_lightness-full = Red lightness
tool-colour_equalizer-control-red_lightness-promise = Changes the lightness of red tones (darktable: brightness).
tool-colour_equalizer-control-orange_lightness-label = Orange
tool-colour_equalizer-control-orange_lightness-full = Orange lightness
tool-colour_equalizer-control-orange_lightness-promise = Changes the lightness of orange tones (darktable: brightness).
tool-colour_equalizer-control-yellow_lightness-label = Yellow
tool-colour_equalizer-control-yellow_lightness-full = Yellow lightness
tool-colour_equalizer-control-yellow_lightness-promise = Changes the lightness of yellow tones (darktable: brightness).
tool-colour_equalizer-control-green_lightness-label = Green
tool-colour_equalizer-control-green_lightness-full = Green lightness
tool-colour_equalizer-control-green_lightness-promise = Changes the lightness of green tones (darktable: brightness).
tool-colour_equalizer-control-cyan_lightness-label = Cyan
tool-colour_equalizer-control-cyan_lightness-full = Cyan lightness
tool-colour_equalizer-control-cyan_lightness-promise = Changes the lightness of cyan tones (darktable: brightness).
tool-colour_equalizer-control-blue_lightness-label = Blue
tool-colour_equalizer-control-blue_lightness-full = Blue lightness
tool-colour_equalizer-control-blue_lightness-promise = Changes the lightness of blue tones (darktable: brightness).
tool-colour_equalizer-control-purple_lightness-label = Purple
tool-colour_equalizer-control-purple_lightness-full = Purple lightness
tool-colour_equalizer-control-purple_lightness-promise = Changes the lightness of purple tones (darktable: brightness of lavender).
tool-colour_equalizer-control-magenta_lightness-label = Magenta
tool-colour_equalizer-control-magenta_lightness-full = Magenta lightness
tool-colour_equalizer-control-magenta_lightness-promise = Changes the lightness of magenta tones (darktable: brightness).
tool-colour_equalizer-control-range_shift-label = Range shift
tool-colour_equalizer-control-range_shift-full = Range shift
tool-colour_equalizer-control-range_shift-promise = Slides all eight colour ranges round the hue circle together (darktable: node placement).
tool-colour_equalizer-control-curve_smoothing-label = Curve smoothing
tool-colour_equalizer-control-curve_smoothing-full = Curve smoothing
tool-colour_equalizer-control-curve_smoothing-promise = Makes the hue curve sharper or softer between its nodes (darktable: hue curve).
tool-colour_equalizer-control-white_point-label = White point
tool-colour_equalizer-control-white_point-full = White point
tool-colour_equalizer-control-white_point-promise = Sets the white point, and lightness corrections stay below it. The default suits most photos (darktable: white level).
tool-colour_equalizer-control-follow_colour_areas-label = Follow colour areas
tool-colour_equalizer-control-follow_colour_areas-full = Follow colour areas
tool-colour_equalizer-control-follow_colour_areas-promise = Keeps the effect within areas of similar hue and saturation, using a guided filter (darktable: use guided filter).
tool-colour_equalizer-control-hue_radius-label = Hue radius
tool-colour_equalizer-control-hue_radius-full = Hue radius
tool-colour_equalizer-control-hue_radius-promise = Sets how far the guided filter looks when it judges hue. Increase it if hue varies a lot locally or chroma noise is strong (darktable: hue analysis radius).
tool-colour_equalizer-control-saturation_threshold-label = Saturation threshold
tool-colour_equalizer-control-saturation_threshold-full = Saturation threshold
tool-colour_equalizer-control-saturation_threshold-promise = Set saturation threshold for the guided filter. Decrease to allow changes in areas with low chromaticity; increase to restrict changes to higher chromaticities, which increases contrast and avoids brightness changes in low chromaticity areas.
tool-colour_equalizer-control-threshold_sharpness-label = Threshold sharpness
tool-colour_equalizer-control-threshold_sharpness-full = Threshold sharpness
tool-colour_equalizer-control-threshold_sharpness-promise = Sets how sharply the guided filter separates saturations. Increase it for sharp transitions and more contrast; decrease it for smoother ones (darktable: contrast).
tool-colour_equalizer-control-effect_radius-label = Effect radius
tool-colour_equalizer-control-effect_radius-full = Effect radius
tool-colour_equalizer-control-effect_radius-promise = Set radius of applied parameters for the guided filter.
tool-colour_equalizer-picker-white_point-full = White point: pick from the photo
tool-colour_equalizer-picker-white_point-promise = Pick colour from the photo

## Primaries (docs/tools/primaries.md): darktable's rgb primaries, its labels
## and tooltips in British English.

tool-primaries-title = Primaries
    .search = rgb primaries
tool-primaries-description = Moves the red, green and blue primaries, shifting every colour made of them. Reach for it for broad, smooth colour grading.
tool-primaries-enable = Turn { tool-primaries-title } on or off
tool-primaries-control-red_hue-label = Red hue
tool-primaries-control-red_hue-full = Red hue
tool-primaries-control-red_hue-promise = Shifts red towards yellow or magenta.
tool-primaries-control-red_purity-label = Red purity
tool-primaries-control-red_purity-full = Red purity
tool-primaries-control-red_purity-promise = Red primary purity.
tool-primaries-control-green_hue-label = Green hue
tool-primaries-control-green_hue-full = Green hue
tool-primaries-control-green_hue-promise = Shifts green towards cyan or yellow.
tool-primaries-control-green_purity-label = Green purity
tool-primaries-control-green_purity-full = Green purity
tool-primaries-control-green_purity-promise = Green primary purity.
tool-primaries-control-blue_hue-label = Blue hue
tool-primaries-control-blue_hue-full = Blue hue
tool-primaries-control-blue_hue-promise = Shifts blue towards magenta or cyan.
tool-primaries-control-blue_purity-label = Blue purity
tool-primaries-control-blue_purity-full = Blue purity
tool-primaries-control-blue_purity-promise = Blue primary purity.
tool-primaries-control-tint_hue-label = Tint hue
tool-primaries-control-tint_hue-full = Tint hue
tool-primaries-control-tint_hue-promise = Tint hue.
tool-primaries-control-tint_purity-label = Tint purity
tool-primaries-control-tint_purity-full = Tint purity
tool-primaries-control-tint_purity-promise = Tint purity.

## Grain (docs/tools/grain.md): darktable's grain, its labels and tooltips in British
## English.

tool-grain-title = Grain
    .search = grain
tool-grain-description = Adds grain like that of film, fine or coarse. Reach for it to give a photo the texture of film.
tool-grain-enable = Turn { tool-grain-title } on or off
tool-grain-control-coarseness-label = Coarseness
tool-grain-control-coarseness-full = Coarseness
tool-grain-control-coarseness-promise = The grain size (~ISO of the film).
tool-grain-control-strength-label = Strength
tool-grain-control-strength-full = Strength
tool-grain-control-strength-promise = The strength of applied grain.
tool-grain-control-mid_tones_bias-label = Mid-tones bias
tool-grain-control-mid_tones_bias-full = Mid-tones bias
tool-grain-control-mid_tones_bias-promise = Amount of mid-tones bias from the photographic paper response modelling. The greater the bias, the more pronounced the fall-off of the grain in shadows and highlights.

## Soften (docs/tools/soften.md): darktable's soften, its labels and tooltips in
## British English.

tool-soften-title = Soften
    .search = soften
tool-soften-description = Adds a soft glow by blending a blurred, brighter copy over the photo. Reach for it for a dreamy look.
tool-soften-enable = Turn { tool-soften-title } on or off
tool-soften-control-size-label = Size
tool-soften-control-size-full = Size
tool-soften-control-size-promise = The size of blur.
tool-soften-control-saturation-label = Saturation
tool-soften-control-saturation-full = Saturation
tool-soften-control-saturation-promise = The saturation of blur.
tool-soften-control-brightness-label = Brightness
tool-soften-control-brightness-full = Brightness
tool-soften-control-brightness-promise = The brightness of blur.
tool-soften-control-mix-label = Mix
tool-soften-control-mix-full = Mix
tool-soften-control-mix-promise = The mix of effect.

## Vignetting (docs/tools/vignetting.md): darktable's vignetting, its labels and tooltips
## in British English.

tool-vignetting-title = Vignetting
    .search = vignetting
tool-vignetting-description = Darkens or lightens the photo towards its edges, as a lens does. Reach for it to draw the eye to the centre.
tool-vignetting-enable = Turn { tool-vignetting-title } on or off
tool-vignetting-control-size-label = Size
tool-vignetting-control-size-full = Size
tool-vignetting-control-size-promise = How far from the centre the vignette begins, as a percentage of half the photo (darktable: fall-off start).
tool-vignetting-control-feather-label = Feather
tool-vignetting-control-feather-full = Feather
tool-vignetting-control-feather-promise = How wide the fade from the photo to the vignette is, as a percentage of half the photo (darktable: fall-off radius).
tool-vignetting-control-brightness-label = Brightness
tool-vignetting-control-brightness-full = Brightness
tool-vignetting-control-brightness-promise = Strength of effect on brightness.
tool-vignetting-control-saturation-label = Saturation
tool-vignetting-control-saturation-full = Saturation
tool-vignetting-control-saturation-promise = Strength of effect on saturation.
tool-vignetting-group-position_form = Position / form
tool-vignetting-control-horizontal_centre-label = Horizontal centre
tool-vignetting-control-horizontal_centre-full = Horizontal centre
tool-vignetting-control-horizontal_centre-promise = Horizontal offset of centre of the effect.
tool-vignetting-control-vertical_centre-label = Vertical centre
tool-vignetting-control-vertical_centre-full = Vertical centre
tool-vignetting-control-vertical_centre-promise = Vertical offset of centre of the effect.
tool-vignetting-control-shape-label = Shape
tool-vignetting-control-shape-full = Shape
tool-vignetting-control-shape-promise = Shape factor: 0 produces a rectangle, 1 a circle or ellipse, 2 a diamond.
tool-vignetting-control-automatic_ratio-label = Automatic ratio
tool-vignetting-control-automatic_ratio-full = Automatic ratio
tool-vignetting-control-automatic_ratio-promise = Enable to have the ratio automatically follow the image size.
tool-vignetting-control-width_height_ratio-label = Width/height ratio
tool-vignetting-control-width_height_ratio-full = Width/height ratio
tool-vignetting-control-width_height_ratio-promise = Width-to-height ratio.
tool-vignetting-control-dithering-label = Dithering
tool-vignetting-control-dithering-full = Dithering
tool-vignetting-control-dithering-promise = Add some level of random noise to prevent banding.
tool-vignetting-control-dithering-option-off = Off
tool-vignetting-control-dithering-option-output_8_bit = 8-bit output
tool-vignetting-control-dithering-option-output_16_bit = 16-bit output

## Crop (docs/tools/crop.md): darktable's crop, its labels, aspects and tooltips in
## British English; each aspect reads its ratio first, the longer term first, then a name
## where one helps, with no ratio as a decimal after it.
## Size, Show guides' tooltip and the frame's way up's two states are Apertrust's.

tool-crop-title = Crop
    .search = crop|reframe|distortion
tool-crop-description = Changes the framing: keeps the part of the photo you choose, at an aspect or freehand.
tool-crop-enable = Turn { tool-crop-title } on or off
tool-crop-preset-aspect_ratio-label = Aspect ratio
tool-crop-preset-aspect_ratio-full = Aspect ratio
tool-crop-preset-aspect_ratio-promise = Set the aspect ratio. The list is sorted from most square to least square. To enter a custom aspect ratio, type it in the list as x:y or as a decimal.
tool-crop-preset-aspect_ratio-option-freehand = Freehand
tool-crop-preset-aspect_ratio-option-original_image = Original image
tool-crop-preset-aspect_ratio-option-square = Square
tool-crop-preset-aspect_ratio-option-ratio_6_5 = 6:5, print
tool-crop-preset-aspect_ratio-option-ratio_5_4 = 5:4, large format
tool-crop-preset-aspect_ratio-option-ratio_14_11 = 14:11
tool-crop-preset-aspect_ratio-option-ratio_9_7 = 9:7, passport
tool-crop-preset-aspect_ratio-option-ratio_22_17 = 22:17, US Letter
tool-crop-preset-aspect_ratio-option-ratio_4_3 = 4:3, TV
tool-crop-preset-aspect_ratio-option-ratio_7_5 = 7:5
tool-crop-preset-aspect_ratio-option-ratio_sqrt2_1 = √2:1, A4
tool-crop-preset-aspect_ratio-option-ratio_3_2 = 3:2, 35mm
tool-crop-preset-aspect_ratio-option-ratio_16_10 = 16:10
tool-crop-preset-aspect_ratio-option-ratio_phi_1 = φ:1, golden ratio
tool-crop-preset-aspect_ratio-option-ratio_16_9 = 16:9, HDTV
tool-crop-preset-aspect_ratio-option-ratio_1_85_1 = 1.85:1, widescreen
tool-crop-preset-aspect_ratio-option-ratio_2_1 = 2:1, Univisium
tool-crop-preset-aspect_ratio-option-ratio_2_35_1 = 2.35:1, CinemaScope
tool-crop-preset-aspect_ratio-option-ratio_2_37_1 = 2.37:1, ultrawide
tool-crop-preset-aspect_ratio-option-ratio_2_39_1 = 2.39:1, anamorphic
tool-crop-preset-aspect_ratio-option-ratio_65_24 = 65:24, XPan
tool-crop-preset-aspect_ratio-option-ratio_3_1 = 3:1, panorama
# A ratio no option holds: its terms alone.
tool-crop-preset-aspect_ratio-custom = { NUMBER($d, useGrouping: "false") }:{ NUMBER($n, useGrouping: "false") }
tool-crop-preset-aspect_ratio-refused-pair = Invalid ratio format. It should be "number:number".
tool-crop-preset-aspect_ratio-refused-positive = Invalid ratio format. It should be a positive number.
tool-crop-action-flip-label = Crop orientation
tool-crop-action-flip-full = Crop orientation
tool-crop-action-flip-promise = Flip crop orientation between horizontal and vertical.
tool-crop-action-flip-first = Landscape: click for portrait (X)
tool-crop-action-flip-second = Portrait: click for landscape (X)
tool-crop-action-flip-first-name = Landscape orientation
tool-crop-action-flip-second-name = Portrait orientation
tool-crop-action-flip-unavailable = Freehand has no orientation: choose an aspect first
tool-crop-size = Size
# A Crop step in the History tab, after the tool's name: the window's width and height in pixels.
tool-crop-summary = { NUMBER($width, useGrouping: "false") } × { NUMBER($height, useGrouping: "false") }
tool-crop-cursor-crop = Crop
tool-crop-cursor-crop-how = Drag a corner or an edge to resize, Shift keeps the aspect and the centre; drag inside to move, Shift only vertically, { $command } only horizontally; right-click resets the frame
# The words in the centre of Crop's frame on the photo: its size in pixels, then its aspect.
tool-crop-frame-size = { NUMBER($width, useGrouping: "false") } × { NUMBER($height, useGrouping: "false") } px
# What screen readers hear of the frame's size, its words spoken.
tool-crop-frame-size-spoken = { NUMBER($width, useGrouping: "false") } by { NUMBER($height, useGrouping: "false") } { $height ->
    [one] pixel
   *[other] pixels
}
tool-crop-frame-aspect = { NUMBER($d, useGrouping: "false") }:{ NUMBER($n, useGrouping: "false") }
tool-crop-frame-wide = { NUMBER($ratio, minimumFractionDigits: 2, maximumFractionDigits: 2) }:1
tool-crop-frame-tall = 1:{ NUMBER($ratio, minimumFractionDigits: 2, maximumFractionDigits: 2) }
tool-crop-frame-square = 1:1
tool-crop-frame-root-two = √2:1
tool-crop-frame-root-two-tall = 1:√2
tool-crop-frame-golden = φ:1
tool-crop-frame-golden-tall = 1:φ
tool-crop-worked-width = Width
tool-crop-worked-width-promise = The cropped photo's width and height in pixels, as an export writes them before any resize. With an aspect, typing one sets the other; in Freehand each is your own.
tool-crop-worked-width-refused-whole = A whole number of pixels, more than 0.
tool-crop-worked-height = Height
tool-crop-worked-height-promise = { tool-crop-worked-width-promise }
tool-crop-worked-height-refused-whole = { tool-crop-worked-width-refused-whole }
tool-crop-setting-show_guides-label = Show guides
tool-crop-setting-show_guides-full = Show guides
tool-crop-setting-show_guides-promise = The Toolbar's guides inside the frame while you crop, even with the Toolbar's Guides off. A setting of the app, not part of the edit.
tool-crop-collapsible-margins = Margins
tool-crop-control-left-label = Left
tool-crop-control-left-full = Left margin
tool-crop-control-left-promise = The left margin cannot overlap with the right margin.
tool-crop-control-right-label = Right
tool-crop-control-right-full = Right margin
tool-crop-control-right-promise = The right margin cannot overlap with the left margin.
tool-crop-control-top-label = Top
tool-crop-control-top-full = Top margin
tool-crop-control-top-promise = The top margin cannot overlap with the bottom margin.
tool-crop-control-bottom-label = Bottom
tool-crop-control-bottom-full = Bottom margin
tool-crop-control-bottom-promise = The bottom margin cannot overlap with the top margin.
tool-crop-control-aspect_first_term-label = Aspect's first term
tool-crop-control-aspect_first_term-full = Aspect's first term
tool-crop-control-aspect_first_term-promise = The aspect's larger term, negative where the frame is turned from the photo's way up. The Aspect list sets it.
tool-crop-control-aspect_second_term-label = Aspect's second term
tool-crop-control-aspect_second_term-full = Aspect's second term
tool-crop-control-aspect_second_term-promise = The aspect's smaller term. The Aspect list sets it.

## Tones (docs/tools/tones.md): Apertrust's own tool (decision 131).

tool-tones-title = Tones
    .search = tones|highlights|shadows|whites|blacks|tone|light|dark
tool-tones-description = Brightens or darkens the photo's highlights, shadows, whites and blacks, each placed by the photo's own range. Reach for it after Exposure.
tool-tones-enable = Turn { tool-tones-title } on or off
tool-tones-control-highlights-label = Highlights
tool-tones-control-highlights-full = Highlights
tool-tones-control-highlights-promise = Brightens or darkens the bright areas, keeping their texture.
tool-tones-control-shadows-label = Shadows
tool-tones-control-shadows-full = Shadows
tool-tones-control-shadows-promise = Opens or deepens the dark areas, keeping their texture.
tool-tones-control-whites-label = Whites
tool-tones-control-whites-full = Whites
tool-tones-control-whites-promise = Moves the photo's brightest tones, to or from clipping.
tool-tones-control-blacks-label = Blacks
tool-tones-control-blacks-full = Blacks
tool-tones-control-blacks-promise = Moves the photo's deepest tones, deeper or open.

## What each utility is for, and the words of a header's tooltip (docs/gui.md, The
## header's tooltip): a utility's sentence, tool-<utility>-description; what a tool is
## for and what it works on, from darktable's purpose, input and output, tool-kind-<kind>
## and tool-works-<place>; and darktable's input, process and output lines word for
## word, tool-fact-<darktable's words>, each one of darktable's own strings.

tool-scopes-description = Shows how the photo’s tones and colours are spread: histogram, waveform, RGB parade or vectorscope. Reach for it to judge exposure and colour as you edit.
tool-history-description = Lists every change to the photo’s edit, newest first. Reach for it to go back to an earlier step.
tool-metadata-description = What the camera recorded about the selected photos, and the title, description, creator, rights and place you write about them.
tool-info-description = The active photo’s name, date, camera and exposure at a glance.
tool-styles-description = Lists the styles applied to the photo, then every style you have made. Reach for it to give a photo a look in one click.
tool-import-description = Copies photos from a card or a folder into a folder of yours, leaving the source as it is.

tool-kind-corrective = Fixes a problem
tool-kind-creative = Creates a look
tool-kind-corrective-and-creative = Fixes a problem and shapes the look
tool-kind-corrective-or-creative = Fixes a problem or creates a look
tool-kind-mandatory = Needed by every photo
tool-kind-utility = Edits nothing of its own

tool-works-raw = The camera’s raw data
tool-works-scene = The light as captured
tool-works-scene-to-display = From the light as captured to the finished picture
tool-works-display = The finished picture

tool-fact-linear-raw-scene-referred = linear, raw, scene-referred
tool-fact-linear-raw = linear, raw
tool-fact-reconstruction-raw = reconstruction, raw
tool-fact-linear-rgb-scene-referred = linear, RGB, scene-referred
tool-fact-linear-rgb-display-referred = linear, RGB, display-referred
tool-fact-linear-rgb = linear, RGB
tool-fact-linear-rgb-or-xyz = linear, RGB or XYZ
tool-fact-quasi-linear-rgb = quasi-linear, RGB
tool-fact-quasi-linear-rgb-scene-referred = quasi-linear, RGB, scene-referred
tool-fact-non-linear-rgb = non-linear, RGB
tool-fact-non-linear-rgb-scene-referred = non-linear, RGB, scene-referred
tool-fact-non-linear-rgb-display-referred = non-linear, RGB, display-referred
tool-fact-non-linear-lab = non-linear, Lab
tool-fact-non-linear-lab-display-referred = non-linear, Lab, display-referred
tool-fact-linear-or-non-linear-lab-display-referred = linear or non-linear, Lab, display-referred
tool-fact-linear-or-non-linear-rgb-scene-referred = linear or non-linear, RGB, scene-referred
tool-fact-non-linear-rgb-or-lab-display-referred = non-linear, RGB or Lab, display-referred
tool-fact-geometric-rgb = geometric, RGB
tool-fact-geometric-and-reconstruction-rgb = geometric and reconstruction, RGB
tool-fact-frequential-rgb = frequential, RGB
tool-fact-defined-by-profile = defined by profile

## The Metadata tool (decision 110): its groups, each title's tooltip naming its standard,
## ＋ and its facts, each with its label, its standard and tag, and why it has none.

tool-metadata-rows-shown = Rows Shown
tool-metadata-collapsible-basic = Basic
tool-metadata-collapsible-basic-tip = The file and the library
tool-metadata-collapsible-camera = Camera
tool-metadata-collapsible-camera-tip = EXIF · IFD0
tool-metadata-collapsible-exposure = Exposure
tool-metadata-collapsible-exposure-tip = EXIF · Exif IFD
tool-metadata-collapsible-lens = Lens
tool-metadata-collapsible-lens-tip = EXIF · Exif IFD, lens
tool-metadata-collapsible-gps = GPS
tool-metadata-collapsible-gps-tip = EXIF · GPS IFD
tool-metadata-collapsible-content = Content
tool-metadata-collapsible-content-tip = IPTC Core · Content
tool-metadata-collapsible-creator = Creator
tool-metadata-collapsible-creator-tip = IPTC Core · Contact
tool-metadata-collapsible-rights = Rights
tool-metadata-collapsible-rights-tip = IPTC Core · Status, rights
tool-metadata-collapsible-location = Location
tool-metadata-collapsible-location-tip = IPTC Core · Image, location
tool-metadata-collapsible-status = Status
tool-metadata-collapsible-status-tip = IPTC Core · Status
tool-metadata-fact-file_name-label = File name
tool-metadata-fact-file_name-tag = The file’s name
tool-metadata-fact-file_name-none = The file has no name
tool-metadata-fact-folder-label = Folder
tool-metadata-fact-folder-tag = The file’s folder
tool-metadata-fact-folder-none = The file’s folder is not known
tool-metadata-fact-type-label = Type
tool-metadata-fact-type-tag = The format its decoder names
tool-metadata-fact-type-none = The decoder names no format
tool-metadata-fact-size_on_disk-label = Size on disk
tool-metadata-fact-size_on_disk-tag = The file’s size
tool-metadata-fact-size_on_disk-none = The file’s size is not known
tool-metadata-fact-dimensions-label = Dimensions
tool-metadata-fact-dimensions-tag = The developed image, in pixels
tool-metadata-fact-dimensions-none = The image’s size is not known
tool-metadata-fact-edited-label = Edited
tool-metadata-fact-edited-tag = The last step of the edit’s history
tool-metadata-fact-edited-none = The edit’s history has not been read
tool-metadata-field-copy-label = Copy
tool-metadata-field-copy-tag = The name of this virtual copy · apertrust:name
tool-metadata-fact-preserved_file_name-label = Preserved file name
tool-metadata-fact-preserved_file_name-tag = PreservedFileName · xmpMM:PreservedFileName
tool-metadata-fact-preserved_file_name-none = No file name was preserved
tool-metadata-field-title-label = Title
tool-metadata-field-title-tag = Title, which IPTC Core files under Status · dc:title
tool-metadata-field-headline-label = Headline
tool-metadata-field-headline-tag = Headline · photoshop:Headline
tool-metadata-field-description-label = Description
tool-metadata-field-description-tag = Description · dc:description
tool-metadata-field-description_writer-label = Description writer
tool-metadata-field-description_writer-tag = Description Writer · photoshop:CaptionWriter
tool-metadata-field-notes-label = Notes
tool-metadata-field-notes-tag = Apertrust’s own · apertrust:notes
tool-metadata-field-creator-label = Creator
tool-metadata-field-creator-tag = Creator · dc:creator
tool-metadata-field-job_title-label = Job title
tool-metadata-field-job_title-tag = Creator’s Jobtitle · photoshop:AuthorsPosition
tool-metadata-field-email-label = Email
tool-metadata-field-email-tag = Creator’s Contact Info, Email · Iptc4xmpCore:CiEmailWork
tool-metadata-field-website-label = Website
tool-metadata-field-website-tag = Creator’s Contact Info, Web URL · Iptc4xmpCore:CiUrlWork
tool-metadata-field-phone-label = Phone
tool-metadata-field-phone-tag = Creator’s Contact Info, Phone · Iptc4xmpCore:CiTelWork
tool-metadata-field-address-label = Address
tool-metadata-field-address-tag = Creator’s Contact Info, Address · Iptc4xmpCore:CiAdrExtadr
tool-metadata-field-contact_city-label = City
tool-metadata-field-contact_city-tag = Creator’s Contact Info, City · Iptc4xmpCore:CiAdrCity
tool-metadata-field-contact_region-label = Region
tool-metadata-field-contact_region-tag = Creator’s Contact Info, State/Province · Iptc4xmpCore:CiAdrRegion
tool-metadata-field-postal_code-label = Postal code
tool-metadata-field-postal_code-tag = Creator’s Contact Info, Postal Code · Iptc4xmpCore:CiAdrPcode
tool-metadata-field-contact_country-label = Country
tool-metadata-field-contact_country-tag = Creator’s Contact Info, Country · Iptc4xmpCore:CiAdrCtry
tool-metadata-field-copyright_notice-label = Copyright notice
tool-metadata-field-copyright_notice-tag = Copyright Notice · dc:rights
tool-metadata-field-usage_terms-label = Rights usage terms
tool-metadata-field-usage_terms-tag = Rights Usage Terms · xmpRights:UsageTerms
tool-metadata-field-copyright_status-label = Copyright status
tool-metadata-field-copyright_status-tag = Copyright Status · xmpRights:Marked
tool-metadata-field-web_statement-label = Web statement
tool-metadata-field-web_statement-tag = Web Statement of Rights · xmpRights:WebStatement
tool-metadata-field-credit_line-label = Credit line
tool-metadata-field-credit_line-tag = Credit Line · photoshop:Credit
tool-metadata-field-source-label = Source
tool-metadata-field-source-tag = Source · photoshop:Source
tool-metadata-field-publisher-label = Publisher
tool-metadata-field-publisher-tag = Publisher, Dublin Core · dc:publisher
tool-metadata-field-sublocation-label = Sublocation
tool-metadata-field-sublocation-tag = Sublocation · Iptc4xmpCore:Location
tool-metadata-field-city-label = City
tool-metadata-field-city-tag = City · photoshop:City
tool-metadata-field-state-label = State or province
tool-metadata-field-state-tag = Province/State · photoshop:State
tool-metadata-field-country-label = Country
tool-metadata-field-country-tag = Country · photoshop:Country
tool-metadata-field-country_code-label = Country code
tool-metadata-field-country_code-tag = Country Code · Iptc4xmpCore:CountryCode
tool-metadata-field-instructions-label = Instructions
tool-metadata-field-instructions-tag = Instructions · photoshop:Instructions
tool-metadata-field-job_id-label = Job id
tool-metadata-field-job_id-tag = Job Identifier · photoshop:TransmissionReference
tool-metadata-field-date_created-label = Date created
tool-metadata-field-date_created-tag = Date Created · photoshop:DateCreated
tool-metadata-field-genre-label = Intellectual genre
tool-metadata-field-genre-tag = Intellectual Genre · Iptc4xmpCore:IntellectualGenre
tool-metadata-field-scene_code-label = Scene code
tool-metadata-field-scene_code-tag = Scene Code · Iptc4xmpCore:Scene
tool-metadata-field-subject_code-label = Subject code
tool-metadata-field-subject_code-tag = Subject Code · Iptc4xmpCore:SubjectCode
tool-metadata-fact-make-label = Make
tool-metadata-fact-make-tag = Make, EXIF 0x010F
tool-metadata-fact-make-none = The camera recorded no make
tool-metadata-fact-model-label = Model
tool-metadata-fact-model-tag = Model, EXIF 0x0110
tool-metadata-fact-model-none = The camera recorded no model
tool-metadata-fact-serial_number-label = Serial number
tool-metadata-fact-serial_number-tag = BodySerialNumber, EXIF 0xA431
tool-metadata-fact-serial_number-none = The camera recorded no serial number
tool-metadata-fact-owner_name-label = Owner name
tool-metadata-fact-owner_name-tag = CameraOwnerName, EXIF 0xA430
tool-metadata-fact-owner_name-none = The camera recorded no owner
tool-metadata-fact-software-label = Software
tool-metadata-fact-software-tag = Software, EXIF 0x0131
tool-metadata-fact-software-none = The camera recorded no software
tool-metadata-fact-date_time-label = Date and time (file)
tool-metadata-fact-date_time-tag = DateTime, SubSecTime and OffsetTime, EXIF 0x0132, 0x9290, 0x9010
tool-metadata-fact-date_time-none = The camera recorded no date and time
tool-metadata-fact-orientation-label = Orientation
tool-metadata-fact-orientation-tag = Orientation, EXIF 0x0112
tool-metadata-fact-orientation-none = The camera recorded no orientation
tool-metadata-fact-resolution-label = Resolution
tool-metadata-fact-resolution-tag = XResolution, YResolution and ResolutionUnit, EXIF 0x011A, 0x011B, 0x0128
tool-metadata-fact-resolution-none = The camera recorded no resolution
tool-metadata-fact-artist-label = Artist (camera’s)
tool-metadata-fact-artist-tag = Artist, EXIF 0x013B
tool-metadata-fact-artist-none = The camera recorded no artist
tool-metadata-fact-copyright-label = Copyright (camera’s)
tool-metadata-fact-copyright-tag = Copyright, EXIF 0x8298
tool-metadata-fact-copyright-none = The camera recorded no copyright
tool-metadata-fact-image_description-label = Image description (camera’s)
tool-metadata-fact-image_description-tag = ImageDescription, EXIF 0x010E
tool-metadata-fact-image_description-none = The camera recorded no description
tool-metadata-fact-date_taken-label = Date taken
tool-metadata-fact-date_taken-tag = DateTimeOriginal, SubSecTimeOriginal and OffsetTimeOriginal, EXIF 0x9003, 0x9291, 0x9011
tool-metadata-fact-date_taken-none = The camera recorded no date taken
tool-metadata-fact-date_digitised-label = Date digitised
tool-metadata-fact-date_digitised-tag = DateTimeDigitized, SubSecTimeDigitized and OffsetTimeDigitized, EXIF 0x9004, 0x9292, 0x9012
tool-metadata-fact-date_digitised-none = The camera recorded no date digitised
tool-metadata-fact-exposure_time-label = Exposure time
tool-metadata-fact-exposure_time-tag = ExposureTime, EXIF 0x829A
tool-metadata-fact-exposure_time-none = The camera recorded no exposure time
tool-metadata-fact-aperture-label = Aperture
tool-metadata-fact-aperture-tag = FNumber, EXIF 0x829D
tool-metadata-fact-aperture-none = The camera recorded no aperture
tool-metadata-fact-iso-label = ISO
tool-metadata-fact-iso-tag = PhotographicSensitivity and SensitivityType, EXIF 0x8827, 0x8830
tool-metadata-fact-iso-none = The camera recorded no ISO
tool-metadata-fact-exposure_bias-label = Exposure bias
tool-metadata-fact-exposure_bias-tag = ExposureBiasValue, EXIF 0x9204
tool-metadata-fact-exposure_bias-none = The camera recorded no exposure bias
tool-metadata-fact-exposure_program-label = Exposure program
tool-metadata-fact-exposure_program-tag = ExposureProgram, EXIF 0x8822
tool-metadata-fact-exposure_program-none = The camera recorded no exposure program
tool-metadata-fact-exposure_mode-label = Exposure mode
tool-metadata-fact-exposure_mode-tag = ExposureMode, EXIF 0xA402
tool-metadata-fact-exposure_mode-none = The camera recorded no exposure mode
tool-metadata-fact-metering_mode-label = Metering mode
tool-metadata-fact-metering_mode-tag = MeteringMode, EXIF 0x9207
tool-metadata-fact-metering_mode-none = The camera recorded no metering mode
tool-metadata-fact-flash-label = Flash
tool-metadata-fact-flash-tag = Flash, EXIF 0x9209
tool-metadata-fact-flash-none = The camera recorded no flash
tool-metadata-fact-white_balance-label = White balance
tool-metadata-fact-white_balance-tag = WhiteBalance and LightSource, EXIF 0xA403, 0x9208
tool-metadata-fact-white_balance-none = The camera recorded no white balance
tool-metadata-fact-scene_type-label = Scene type
tool-metadata-fact-scene_type-tag = SceneCaptureType, EXIF 0xA406
tool-metadata-fact-scene_type-none = The camera recorded no scene type
tool-metadata-fact-subject_distance-label = Subject distance
tool-metadata-fact-subject_distance-tag = SubjectDistance and SubjectDistanceRange, EXIF 0x9206, 0xA40C
tool-metadata-fact-subject_distance-none = The camera recorded no subject distance
tool-metadata-fact-digital_zoom-label = Digital zoom
tool-metadata-fact-digital_zoom-tag = DigitalZoomRatio, EXIF 0xA404
tool-metadata-fact-digital_zoom-none = The camera recorded no digital zoom
tool-metadata-fact-contrast-label = Contrast
tool-metadata-fact-contrast-tag = Contrast, EXIF 0xA408
tool-metadata-fact-contrast-none = The camera recorded no contrast
tool-metadata-fact-saturation-label = Saturation
tool-metadata-fact-saturation-tag = Saturation, EXIF 0xA409
tool-metadata-fact-saturation-none = The camera recorded no saturation
tool-metadata-fact-sharpness-label = Sharpness
tool-metadata-fact-sharpness-tag = Sharpness, EXIF 0xA40A
tool-metadata-fact-sharpness-none = The camera recorded no sharpness
tool-metadata-fact-brightness-label = Brightness
tool-metadata-fact-brightness-tag = BrightnessValue, EXIF 0x9203
tool-metadata-fact-brightness-none = The camera recorded no brightness
tool-metadata-fact-colour_space-label = Colour space
tool-metadata-fact-colour_space-tag = ColorSpace, EXIF 0xA001
tool-metadata-fact-colour_space-none = The camera recorded no colour space
tool-metadata-fact-unique_image_id-label = Unique image ID
tool-metadata-fact-unique_image_id-tag = ImageUniqueID, EXIF 0xA420
tool-metadata-fact-unique_image_id-none = The camera recorded no unique image ID
tool-metadata-fact-lens-label = Lens
tool-metadata-fact-lens-tag = LensModel, EXIF 0xA434
tool-metadata-fact-lens-none = The camera recorded no lens
tool-metadata-fact-lens_make-label = Lens make
tool-metadata-fact-lens_make-tag = LensMake, EXIF 0xA433
tool-metadata-fact-lens_make-none = The camera recorded no lens make
tool-metadata-fact-lens_serial_number-label = Lens serial number
tool-metadata-fact-lens_serial_number-tag = LensSerialNumber, EXIF 0xA435
tool-metadata-fact-lens_serial_number-none = The camera recorded no lens serial number
tool-metadata-fact-lens_specification-label = Lens specification
tool-metadata-fact-lens_specification-tag = LensSpecification, EXIF 0xA432
tool-metadata-fact-lens_specification-none = The camera recorded no lens specification
tool-metadata-fact-focal_length-label = Focal length
tool-metadata-fact-focal_length-tag = FocalLength, EXIF 0x920A
tool-metadata-fact-focal_length-none = The camera recorded no focal length
tool-metadata-fact-focal_length_35mm-label = 35 mm equivalent
tool-metadata-fact-focal_length_35mm-tag = FocalLengthIn35mmFilm, EXIF 0xA405
tool-metadata-fact-focal_length_35mm-none = Neither a 35 mm equivalent nor a crop factor is recorded
tool-metadata-fact-crop_factor-label = Crop factor
tool-metadata-fact-crop_factor-tag = Worked out as darktable does, from FocalLengthIn35mmFilm or the focal plane’s resolution
tool-metadata-fact-crop_factor-none = Nothing the camera recorded gives a crop factor
tool-metadata-fact-max_aperture-label = Maximum aperture
tool-metadata-fact-max_aperture-tag = MaxApertureValue, EXIF 0x9205
tool-metadata-fact-max_aperture-none = The camera recorded no maximum aperture
tool-metadata-fact-latitude-label = Latitude
tool-metadata-fact-latitude-tag = GPSLatitude and GPSLatitudeRef, EXIF GPS 0x0002, 0x0001
tool-metadata-fact-latitude-none = The camera recorded no location
tool-metadata-fact-longitude-label = Longitude
tool-metadata-fact-longitude-tag = GPSLongitude and GPSLongitudeRef, EXIF GPS 0x0004, 0x0003
tool-metadata-fact-longitude-none = The camera recorded no location
tool-metadata-fact-altitude-label = Altitude
tool-metadata-fact-altitude-tag = GPSAltitude and GPSAltitudeRef, EXIF GPS 0x0006, 0x0005
tool-metadata-fact-altitude-none = The camera recorded no altitude
tool-metadata-fact-direction-label = Direction
tool-metadata-fact-direction-tag = GPSImgDirection and GPSImgDirectionRef, EXIF GPS 0x0011, 0x0010
tool-metadata-fact-direction-none = The camera recorded no direction
tool-metadata-fact-gps_time-label = GPS time
tool-metadata-fact-gps_time-tag = GPSDateStamp and GPSTimeStamp, EXIF GPS 0x001D, 0x0007
tool-metadata-fact-gps_time-none = The camera recorded no GPS time
tool-metadata-fact-speed-label = Speed
tool-metadata-fact-speed-tag = GPSSpeed and GPSSpeedRef, EXIF GPS 0x000D, 0x000C
tool-metadata-fact-speed-none = The camera recorded no speed
tool-metadata-fact-accuracy-label = Accuracy
tool-metadata-fact-accuracy-tag = GPSHPositioningError, EXIF GPS 0x001F
tool-metadata-fact-accuracy-none = The camera recorded no accuracy
tool-metadata-fact-satellites-label = Satellites
tool-metadata-fact-satellites-tag = GPSSatellites, EXIF GPS 0x0008
tool-metadata-fact-satellites-none = The camera recorded no satellites
tool-metadata-fact-map_datum-label = Map datum
tool-metadata-fact-map_datum-tag = GPSMapDatum, EXIF GPS 0x0012
tool-metadata-fact-map_datum-none = The camera recorded no map datum
tool-metadata-fact-rating-label = Rating
tool-metadata-fact-colour_labels-label = Colour labels
