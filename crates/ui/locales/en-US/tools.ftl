# The tools' words in American English (docs/gui.md, Tool panels from definitions): an
# overlay of en-GB/tools.ftl, not a copy. It holds only the messages whose words American
# English spells differently, with en-GB's variables, among them darktable's module names,
# which are American upstream (Color calibration); every other message is en-GB's.

## Highlight reconstruction

tool-highlight_reconstruction-control-combine-promise = Combine closely related clipped segments by morphological operations. This often leads to improved color reconstruction for tiny segments before dark background.
tool-highlight_reconstruction-control-candidating-promise = Select inpainting after segmentation analysis. Increase to favor candidates found in segmentation analysis, decrease for opposed means inpainting.
tool-highlight_reconstruction-control-inpaint_flat_colour-label = Inpaint a flat color
tool-highlight_reconstruction-control-inpaint_flat_colour-full = Inpaint a flat color

## Demosaic

tool-demosaic-control-method-option-photosite_colour = Photosite color (debug)
tool-demosaic-control-method-option-photosite_colour_x_trans = Photosite color (debug)
tool-demosaic-control-colour_smoothing-label = Color smoothing
tool-demosaic-control-colour_smoothing-full = Color smoothing
tool-demosaic-control-colour_smoothing-promise = How many color smoothing median steps after demosaicing.
tool-demosaic-control-radius-promise = Capture sharpen radius should reflect the overall Gaussian-type blur of the camera sensor, possibly the anti-aliasing filter and the lens. Increasing this too far will soon lead to artifacts like halos and ringing, especially when used with a large iterations setting. A radius set to zero will be recalculated automatically the next run; use for presets.
tool-demosaic-control-corner_boost-promise = Further increase sharpen radius at image corners; the sharp center of the image will not be affected.
tool-demosaic-control-sharp_centre-label = Sharp center
tool-demosaic-control-sharp_centre-full = Capture sharpen sharp center
tool-demosaic-control-sharp_centre-promise = Adjust to the sharp image center.

## Dynamic range, its method AgX

# Words that American English spells differently (docs/tools/agx.md).
tool-dynamic_range-control-method-option-agx-promise = AgX: natural highlights and colors, the default (darktable: agx)
tool-dynamic_range-tab-agx_colours = Colors
tool-dynamic_range-tab-agx_colours-promise = How bright colors are handled: the color style and each color’s fade and hue shift before and after the curve (darktable: primaries)
tool-dynamic_range-tab-sigmoid_colours = Colors
tool-dynamic_range-tab-sigmoid_colours-promise = How bright colors are handled: faded to white or kept, and each color’s fade and hue shift (darktable: color processing, preserve hue, primaries)
tool-dynamic_range-control-agx_white_point-promise = How far above mid-gray the white point is, in EV: lighter than this is clipped to white (darktable: white relative exposure).
tool-dynamic_range-control-agx_black_point-promise = How far below mid-gray the black point is, in EV: darker than this is clipped to black (darktable: black relative exposure).
tool-dynamic_range-control-agx_subject_exposure-promise = Where the subject sits, in EV from mid-gray: the curve turns around it (darktable: pivot relative exposure).
tool-dynamic_range-preset-agx_colour_style-label = Color style
tool-dynamic_range-preset-agx_colour_style-full = Color style
tool-dynamic_range-control-agx_colour_adjustments-label = Color adjustments
tool-dynamic_range-control-agx_colour_adjustments-full = Color adjustments
tool-dynamic_range-control-agx_red_hue_back-promise = Reverses the color shift in reds (darktable: red reverse rotation).
tool-dynamic_range-control-agx_green_hue_back-promise = Reverses the color shift in greens (darktable: green reverse rotation).
tool-dynamic_range-control-agx_blue_hue_back-promise = Reverses the color shift in blues (darktable: blue reverse rotation).
tool-dynamic_range-control-agx_base_primaries-promise = Color space primaries to use as the base for the adjustments below. Export profile uses the profile set in Output Color Profile.

# The Sigmoid method's words that American English spells differently (docs/tools/sigmoid.md).
tool-dynamic_range-control-sigmoid_contrast-promise = The curve’s slope around middle gray; higher brings the highlights and shadows in sooner (darktable: contrast).
tool-dynamic_range-control-sigmoid_bright_colours-label = Bright colors
tool-dynamic_range-control-sigmoid_bright_colours-full = Bright colors
tool-dynamic_range-control-sigmoid_bright_colours-promise = How the brightest colors reach white: Fade to white lets them pale as they brighten, each channel on its own curve; Keep color keeps their color, the curve on their brightness (darktable: color processing, per channel or RGB ratio).
tool-dynamic_range-control-sigmoid_bright_colours-option-keep_colour = Keep color
tool-dynamic_range-control-sigmoid_base_primaries-promise = Color space primaries to use as the base for the adjustments above. Working profile uses the profile set in Input Color Profile (darktable: base primaries).

## Input color profile

tool-input_colour_profile-title = Input Color Profile
    .search = input color profile
tool-input_colour_profile-control-input_profile-promise = The color profile the camera's colors are read in.
tool-input_colour_profile-control-input_profile-option-standard_colour_matrix = Standard color matrix
tool-input_colour_profile-control-working_profile-promise = The color space every tool after this one works in.
tool-input_colour_profile-control-gamut_clipping-promise = Confine Lab values to gamut of RGB color space.

## Output color profile

tool-output_colour_profile-title = Output Color Profile
    .search = output color profile
tool-output_colour_profile-control-export_profile-promise = The color profile the image is exported in.

## White balance

tool-white_balance-control-temperature-promise = The color temperature, in kelvin.
tool-white_balance-control-tint-promise = The color tint of the light, from green (−) to magenta (+). 0 is neutral.
tool-white_balance-picker-spot-promise = Make an area neutral: drag over something white or gray
tool-white_balance-preset-light_presets-option-picked_area-promise = Drag over something that should be white or gray.
tool-white_balance-preset-light_presets-option-calibration_reference-promise = The camera's reference balance; set the light in Color Calibration.
tool-white_balance-preset-light_presets-option-from_colour_calibration = From Color Calibration
tool-white_balance-preset-light_presets-option-from_colour_calibration-promise = The light is set in Color Calibration. To set it here again, choose From White Balance there.
tool-white_balance-unavailable-handed_over = The light is set in Color Calibration. These values only prepare the raw for demosaic.
tool-white_balance-unavailable-no_matrix = Needs a color profile for this camera; none is available yet.
tool-white_balance-warning-white_balance_applied_twice-promise = Color Calibration adapts from its own light while these coefficients already balance the photo.
tool-white_balance-warning-not_prepared_for_colour_calibration = Not prepared for Color Calibration
tool-white_balance-warning-not_prepared_for_colour_calibration-promise = Color Calibration follows these multipliers, so the colors come out off.
tool-white_balance-action-fix-promise = Applies the light once. The photo's colors change; Undo brings them back. Leave it if these coefficients were measured on a D65 screen.
tool-white_balance-control-emerald-promise = What a four-color sensor's emerald photosites are multiplied by.
tool-white_balance-control-light-option-high_temp_mercury_vapor = High temp. mercury-vapor
tool-white_balance-control-light-option-sodium_vapor_fluorescent = Sodium-vapor fluorescent
tool-white_balance-control-light-option-high_temp_mercury_vapor_fluorescent = High temp. mercury-vapor fluorescent
tool-white_balance-preset-light_presets-listed-high_temp_mercury_vapor = High temp. mercury-vapor
tool-white_balance-preset-light_presets-listed-sodium_vapor_fluorescent = Sodium-vapor fluorescent
tool-white_balance-preset-light_presets-listed-high_temp_mercury_vapor_fluorescent = High temp. mercury-vapor fluorescent
tool-white_balance-control-prepare_for_colour_calibration-label = Prepare for Color Calibration
tool-white_balance-control-prepare_for_colour_calibration-full = Prepare the photo for Color Calibration
tool-white_balance-control-prepare_for_colour_calibration-promise = Keeps these coefficients a reference for Color Calibration. Leave on; turn off only for coefficients measured on a D65 screen.

## Rotate and perspective

tool-rotate_and_perspective-action-auto-promise = Automatically analyze line structure in image. Ctrl+click for an additional edge enhancement, Shift+click for an additional detail enhancement, Ctrl+Shift+click for both.

## Lens correction

tool-lens_correction-description = Corrects the lens’s distortion, color fringes and dark corners, from the corrections the raw carries.
tool-lens_correction-control-radius-promise = Radius of uncorrected center.
tool-lens_correction-unavailable-monochrome = A monochrome photo has no color fringes to correct.

## Orientation

tool-orientation-action-rotate_90_anticlockwise-label = Rotate 90° counterclockwise
tool-orientation-action-rotate_90_anticlockwise-full = Rotate 90° counterclockwise
    .toolbar = Rotate left
    .menu = Rotate 90° Counterclockwise
tool-orientation-action-rotate_90_anticlockwise-promise = Rotate the image 90° counterclockwise.
tool-orientation-cursor-rotate_90_anticlockwise-how = Click the photo to rotate it 90° counterclockwise.

## Exposure

tool-exposure-setting-picker_target-option-middle_grey = Middle gray
tool-exposure-picker-exposure-promise-middle_grey = Make an area middle gray
tool-exposure-picker-exposure-hint-middle_grey = Make an area middle gray

## Color calibration

tool-colour_calibration-title = Color Calibration
    .search = color calibration|channel mixer|white balance|monochrome
tool-colour_calibration-control-method-promise = How the light is adapted to white, and the color space the tool works in. Best (CAT16, 2016) is more robust and accurate. Classic (Bradford, 1985) is consistent with the ICC v4 toolchain. Original (non-linear Bradford, 1985) can give better results than Classic, but is unreliable. Simple (XYZ) is a simple scaling in XYZ space, not recommended in general. None disables any adaptation and uses the pipeline's working RGB.
tool-colour_calibration-control-light-promise = The light the scene was lit by, which the adaptation turns into white: a standard light, one at a temperature, the camera's own or a custom color.
tool-colour_calibration-control-hue-promise = The color of the light, around the pipeline's white.
tool-colour_calibration-control-gamut_compression-promise = Pulls back colors too intense to show, such as neon and stage lights.
tool-colour_calibration-control-clip_out_of_range_colours-label = Clip out-of-range colors
tool-colour_calibration-control-clip_out_of_range_colours-full = Clip out-of-range colors
tool-colour_calibration-readout-cct-daylight-promise = Approximated correlated color temperature. This light can be accurately modeled by a daylight spectrum, so its temperature is relevant and meaningful with Daylight.
tool-colour_calibration-readout-cct-black_body-promise = Approximated correlated color temperature. This light can be accurately modeled by a black body spectrum, so its temperature is relevant and meaningful with Black body.
tool-colour_calibration-readout-cct-invalid-promise = Approximated correlated color temperature. This light cannot be accurately modeled by a daylight or black body spectrum, so its temperature is not relevant and meaningful and you need to use a custom light.
tool-colour_calibration-readout-cct-undefined-promise = The approximated correlated color temperature cannot be computed at all, so you need to use a custom light.
tool-colour_calibration-readout-cct-swatch = This is the color of the scene light before chromatic adaptation. This color will be turned into pure white by the adaptation.
tool-colour_calibration-collapsible-colourfulness = Colorfulness
tool-colour_calibration-setting-picker_target-option-colour = Color
tool-colour_calibration-setting-target_chroma-promise = How colorful the picked area becomes; 0 is gray
tool-colour_calibration-setting-target_lightness-promise = The target color's lightness, CIE L*; a pick changes an area's color, not its lightness
tool-colour_calibration-setting-picker_target-option-neutral-promise = The picked area becomes neutral gray
tool-colour_calibration-control-red_balanced-promise = Keeps the three at a sum of 1, so the mix shifts color, not brightness.
tool-colour_calibration-control-green_balanced-promise = Keeps the three at a sum of 1, so the mix shifts color, not brightness.
tool-colour_calibration-control-blue_balanced-promise = Keeps the three at a sum of 1, so the mix shifts color, not brightness.
tool-colour_calibration-control-colourfulness_red-full = Colorfulness, red
tool-colour_calibration-control-colourfulness_red-promise = Makes colors more or less colorful by their red, keeping their brightness. 0 = untouched.
tool-colour_calibration-control-colourfulness_green-full = Colorfulness, green
tool-colour_calibration-control-colourfulness_green-promise = Makes colors more or less colorful by their green, keeping their brightness. 0 = untouched.
tool-colour_calibration-control-colourfulness_blue-full = Colorfulness, blue
tool-colour_calibration-control-colourfulness_blue-promise = Makes colors more or less colorful by their blue, keeping their brightness. 0 = untouched.
tool-colour_calibration-control-colourfulness_balanced-full = Colorfulness, balanced
tool-colour_calibration-control-colourfulness_balanced-promise = Takes the three weights' mean from each, so the average color keeps its colorfulness.
tool-colour_calibration-control-brightness_balanced-promise = Takes the three weights' mean from each, so the average color keeps its brightness.
tool-colour_calibration-control-black_and_white_red-promise = How much of the input's red the gray takes. Any weight off 0 makes the photo gray. 0 = untouched.
tool-colour_calibration-control-black_and_white_green-promise = How much of the input's green the gray takes. Any weight off 0 makes the photo gray. 0 = untouched.
tool-colour_calibration-control-black_and_white_blue-promise = How much of the input's blue the gray takes. Any weight off 0 makes the photo gray. 0 = untouched.
tool-colour_calibration-control-black_and_white_balanced-promise = Scales the gray's three weights so they add up to 1, keeping the photo's brightness.
tool-colour_calibration-collapsible-calibrate_with_colour_checker = Calibrate with a color checker
tool-colour_calibration-setting-chart-full = Color checker chart
tool-colour_calibration-setting-optimise_for-label = Optimize for
tool-colour_calibration-setting-optimise_for-full = Colors the color checker favors
tool-colour_calibration-setting-optimise_for-promise = The colors the fit gets closest. Neutral colors give the lowest average ΔE, saturated colors the lowest maximum.
tool-colour_calibration-setting-optimise_for-option-neutral = Neutral colors
tool-colour_calibration-setting-optimise_for-option-saturated = Saturated colors
tool-colour_calibration-setting-optimise_for-option-skin = Skin and soil colors
tool-colour_calibration-setting-optimise_for-option-foliage = Foliage colors
tool-colour_calibration-setting-optimise_for-option-sky = Sky and water colors
tool-colour_calibration-setting-patch_scale-full = Color checker patch scale
tool-colour_calibration-setting-patch_scale-promise = How much of each patch is read, from its center: less where the chart's frame is loose or casts shadows.

## Tone equalizer

tool-tone_equalizer-control-zone_steps-promise = 0 turns the steps off. Higher values posterize the zones into steps, helping the filter produce piecewise smooth areas with high Follow edges values (darktable: mask quantization).

## Color balance (docs/tools/colour-balance.md)

tool-colour_balance-title = Color Balance
    .search = color balance rgb|offset power slope|cdl|color grading|contrast|hue|vibrance|saturation
tool-colour_balance-description = Color grading: shifts the color of the shadows, mid-tones and highlights separately, each picked out by its zone. Reach for it to give a photo its color mood.
tool-colour_balance-tab-colour_grading = Color grading
tool-colour_balance-control-vibrance-promise = Increases colorfulness mostly on low-chroma colors (darktable: global vibrance).
tool-colour_balance-control-chroma-promise = Increases colorfulness at the same luminance, across the whole photo (darktable: global chroma).
tool-colour_balance-control-brightness-promise = Brighter or darker, each color keeping its saturation (darktable: global brilliance).
tool-colour_balance-control-chroma_shadows-promise = Increases colorfulness at the same luminance, mostly in the shadows (darktable: shadows of linear chroma grading).
tool-colour_balance-control-chroma_mid_tones-promise = Increases colorfulness at the same luminance, mostly in the mid-tones (darktable: mid-tones of linear chroma grading).
tool-colour_balance-control-chroma_highlights-promise = Increases colorfulness at the same luminance, mostly in the highlights (darktable: highlights of linear chroma grading).
tool-colour_balance-control-global_hue-promise = Hue of the color added to every tone (darktable: global offset hue).
tool-colour_balance-control-global_chroma-promise = How strongly that color is added to every tone (darktable: global offset chroma).
tool-colour_balance-control-shadows_hue-promise = Hue of the color added to the shadows (darktable: shadows lift hue).
tool-colour_balance-control-shadows_chroma-promise = How strongly that color is added to the shadows (darktable: shadows lift chroma).
tool-colour_balance-control-mid_tones_hue-promise = Hue of the color added to the mid-tones (darktable: power hue).
tool-colour_balance-control-mid_tones_chroma-promise = How strongly that color is added to the mid-tones (darktable: power chroma).
tool-colour_balance-control-highlights_hue-promise = Hue of the color added to the highlights (darktable: highlights gain hue).
tool-colour_balance-control-highlights_chroma-promise = How strongly that color is added to the highlights (darktable: highlights gain chroma).
tool-colour_balance-control-saturation_formula-promise = Chooses the color space saturation is measured in (darktable: saturation formula; UCS 22 is darktable UCS (2022)).
tool-colour_balance-control-mid_tones_centre-label = Mid-tones center
tool-colour_balance-control-mid_tones_centre-full = Mid-tones center
tool-colour_balance-control-contrast_pivot-promise = The gray that Contrast leaves unchanged, as a percentage of white (darktable: contrast gray fulcrum).
tool-colour_balance-picker-global_hue-promise = Picks the color opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.
tool-colour_balance-picker-shadows_hue-promise = Picks the color opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.
tool-colour_balance-picker-mid_tones_hue-promise = Picks the color opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.
tool-colour_balance-picker-highlights_hue-promise = Picks the color opposite the selected area's. Ctrl-click, Cmd-click on the Mac, picks the area's own.
tool-colour_balance-picker-white_point-promise = Pick color from the photo
tool-colour_balance-picker-contrast_pivot-promise = Pick color from the photo

## Color equalizer

tool-colour_equalizer-title = Color Equalizer
    .search = color equalizer|color zones|hsl
tool-colour_equalizer-control-range_shift-promise = Slides all eight color ranges round the hue circle together (darktable: node placement).
tool-colour_equalizer-control-follow_colour_areas-label = Follow color areas
tool-colour_equalizer-control-follow_colour_areas-full = Follow color areas
tool-colour_equalizer-picker-white_point-promise = Pick color from the photo

## Curves

tool-curves-description = Reshapes the photo’s tones and colors with curves, brightening or darkening any range of them. Reach for it to fine-tune contrast or tint a range of tones.
tool-curves-control-luma-promise = Moves each tone to the height you draw it at. Keeps colors. A straight line = untouched.
tool-curves-control-luma_middle_grey_in_centre-label = Middle gray in the center
tool-curves-control-luma_middle_grey_in_centre-full = Luma middle gray in the center
tool-curves-control-luma_middle_grey_in_centre-promise = Scales the curve so middle gray sits at its center; the photo stays as it is (darktable: compensate middle gray).
tool-curves-control-rgb_middle_grey_in_centre-label = Middle gray in the center
tool-curves-control-rgb_middle_grey_in_centre-full = RGB middle gray in the center
tool-curves-control-rgb_middle_grey_in_centre-promise = Scales the curve so middle gray sits at its center; the photo stays as it is (darktable: compensate middle gray).
tool-curves-control-channels_middle_grey_in_centre-label = Middle gray in the center
tool-curves-control-channels_middle_grey_in_centre-full = Channels’ middle gray in the center
tool-curves-control-channels_middle_grey_in_centre-promise = Scales the red, green and blue curves so middle gray sits at their center; the photo stays as it is (darktable: compensate middle gray).
tool-curves-control-preserve_colours-label = Preserve colors
tool-curves-control-preserve_colours-full = Preserve colors in the Luma curve
tool-curves-control-preserve_colours-promise = What the Luma curve acts on in each pixel, scaling its three channels alike so its color stays.

## Levels

tool-levels-description = Sets where black, middle gray and white fall, stretching the photo’s tones or shifting its mid-tones, on luminance or on each color channel. Reach for it to bring a flat photo to life or to correct a color cast.
tool-levels-control-luma_black-promise = The tone that becomes black; anything darker turns black too. Keeps colors (darktable: black).
tool-levels-control-luma_grey-label = Gray
tool-levels-control-luma_grey-full = Luma gray
tool-levels-control-luma_grey-promise = The tone that becomes middle gray: lower brightens the mid-tones, higher darkens them (darktable: gray).
tool-levels-control-luma_white-promise = The tone that becomes white. Keeps colors (darktable: white).
tool-levels-control-red_grey-label = Gray
tool-levels-control-red_grey-full = Red gray
tool-levels-control-red_grey-promise = The red that becomes middle gray’s: lower brightens the red in the mid-tones, higher darkens it (darktable: gray).
tool-levels-control-green_grey-label = Gray
tool-levels-control-green_grey-full = Green gray
tool-levels-control-green_grey-promise = The green that becomes middle gray’s: lower brightens the green in the mid-tones, higher darkens it (darktable: gray).
tool-levels-control-blue_grey-label = Gray
tool-levels-control-blue_grey-full = Blue gray
tool-levels-control-blue_grey-promise = The blue that becomes middle gray’s: lower brightens the blue in the mid-tones, higher darkens it (darktable: gray).
tool-levels-control-preserve_colours-label = Preserve colors
tool-levels-control-preserve_colours-full = Preserve colors in the Luma levels
tool-levels-control-preserve_colours-promise = What the Luma levels act on in each pixel, scaling its three channels alike so its color stays (darktable: preserve colors).
tool-levels-picker-grey-label = Gray
tool-levels-picker-grey-full = Pick gray
tool-levels-picker-grey-promise = Sets middle gray from a spot of the photo, in the shown tab’s channel (darktable: pick medium gray point from image).
tool-levels-picker-grey-what = Click a spot to make its tone middle gray.
tool-levels-picker-grey-what-touch = Tap a spot to make its tone middle gray.
tool-levels-picker-fit_area-promise = Sets black and white to the darkest and brightest tones of an area you draw, and gray halfway, in the shown tab’s channel. Right-click or Esc to stop (darktable: auto region).
tool-levels-picker-whole_photo-promise = Sets black and white to the photo’s darkest and brightest tones, and gray halfway, in the shown tab’s channel (darktable: auto levels).

## Grain

tool-grain-control-mid_tones_bias-promise = Amount of mid-tones bias from the photographic paper response modeling. The greater the bias, the more pronounced the fall-off of the grain in shadows and highlights.

## Vignetting

tool-vignetting-control-size-promise = How far from the center the vignette begins, as a percentage of half the photo (darktable: fall-off start).
tool-vignetting-control-horizontal_centre-label = Horizontal center
tool-vignetting-control-horizontal_centre-full = Horizontal center
tool-vignetting-control-horizontal_centre-promise = Horizontal offset of center of the effect.
tool-vignetting-control-vertical_centre-label = Vertical center
tool-vignetting-control-vertical_centre-full = Vertical center
tool-vignetting-control-vertical_centre-promise = Vertical offset of center of the effect.

## What each tool and utility is for (docs/gui.md, The header's tooltip)

tool-highlight_reconstruction-description = Keeps clipped highlights from turning magenta and tries to recover their color. Reach for it when the brightest areas look flat or tinted.
tool-demosaic-description = Turns the sensor’s mosaic of red, green and blue into full-color pixels. Usually left as it is: change it when fine detail shows mazes or false color.
tool-dynamic_range-description = The photo’s base rendering: fits the scene’s light into what a screen or a print can show, with natural highlights and colors. Its methods are tone mappers: Sigmoid, the simplest, and AgX, inspired by Blender’s.
tool-input_colour_profile-description = Takes the camera’s colors into the color space every later tool works in. Usually left at the camera’s own matrix.
tool-output_colour_profile-description = Converts the finished picture into the colors of the file you export. Usually left at sRGB, which suits screens and the web.
tool-white_balance-description = The color of the light the photo was taken in, so white comes out white. Color Calibration follows it unless you set the light there.
tool-exposure-description = Brightens or darkens the photo as if you had exposed it differently in the camera, keeping its colors. Usually the first tool to reach for.
tool-colour_calibration-description = Sets the color of the light, mixes the color channels, or turns the photo black and white as film would. Reach for it to remove a color cast.
tool-haze_removal-description = Removes haze and fog, bringing back contrast and color in distant parts of the scene. Reach for it on landscapes that look washed out.
tool-primaries-description = Moves the red, green and blue primaries, shifting every color made of them. Reach for it for broad, smooth color grading.
tool-vignetting-description = Darkens or lightens the photo towards its edges, as a lens does. Reach for it to draw the eye to the center.
tool-scopes-description = Shows how the photo’s tones and colors are spread: histogram, waveform, RGB parade or vectorscope. Reach for it to judge exposure and color as you edit.

## The Metadata tool.

tool-metadata-fact-colour_space-label = Color space
tool-metadata-fact-colour_space-none = The camera recorded no color space
tool-metadata-fact-date_digitised-label = Date digitized
tool-metadata-fact-date_digitised-none = The camera recorded no date digitized
tool-metadata-fact-colour_labels-label = Color labels
tool-crop-cursor-crop-how = Drag a corner or an edge to resize, Shift keeps the aspect and the center; drag inside to move, Shift only vertically, { $command } only horizontally; right-click resets the frame
