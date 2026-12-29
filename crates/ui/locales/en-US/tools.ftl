# The tools' words in American English (docs/gui.md, Tool panels from definitions): an
# overlay of en-GB/tools.ftl, not a copy. It holds only the messages whose words American
# English spells differently, with en-GB's variables, among them darktable's module names,
# which are American upstream (Color calibration); every other message is en-GB's.

## Highlight reconstruction

tool-highlight_reconstruction-control-candidating-promise = Chooses how far the repair trusts colors found around each clipped spot. Raise it to follow the surroundings, lower it to use the simple opposed fill.
tool-highlight_reconstruction-control-rebuild-promise = Rebuilds areas where every color clipped. Pick the mode for the area's diameter: small under 25 pixels, large over 100. Flat modes ignore thin features such as wires.
tool-highlight_reconstruction-control-strength-promise = How much rebuilt detail is added to areas where every color clipped. Raise it for more texture there.
tool-highlight_reconstruction-control-inpaint_flat_colour-label = Inpaint a flat color
tool-highlight_reconstruction-control-inpaint_flat_colour-full = Inpaint a flat color
tool-highlight_reconstruction-control-inpaint_flat_colour-promise = Blends clipped areas towards a flat color. Raise it if magenta remains; high values can leave visible edges around repaired areas.

## Demosaic

tool-demosaic-control-method-option-photosite_colour = Photosite color (debug)
tool-demosaic-control-method-option-photosite_colour_x_trans = Photosite color (debug)
tool-demosaic-control-lmmse_refine-promise = Extra clean-up after LMMSE. Median steps smooth color speckle; refine also recalculates red and blue for more detail.
tool-demosaic-control-colour_smoothing-label = Color smoothing
tool-demosaic-control-colour_smoothing-full = Color smoothing
tool-demosaic-control-colour_smoothing-promise = How many passes smooth color speckle and false color after demosaicing. More passes smooth more.
tool-demosaic-control-sharp_centre-label = Sharp center
tool-demosaic-control-sharp_centre-full = Capture sharpen sharp center

## Dynamic range, its method AgX

# Words that American English spells differently (docs/tools/agx.md).
tool-dynamic_range-control-method-option-agx-promise = Natural highlights and colors, with finer control of the curve and of how colors are handled
tool-dynamic_range-tab-agx_colours = Colors
tool-dynamic_range-tab-agx_colours-promise = How bright colors are handled: the color style and each color’s fade and hue shift before and after the curve
tool-dynamic_range-tab-sigmoid_colours = Colors
tool-dynamic_range-tab-sigmoid_colours-promise = How bright colors are handled: faded to white or kept, and each color’s fade and hue shift
tool-dynamic_range-control-agx_white_point-promise = How far above mid-gray the white point is, in EV: lighter than this is clipped to white.
tool-dynamic_range-control-agx_black_point-promise = How far below mid-gray the black point is, in EV: darker than this is clipped to black.
tool-dynamic_range-control-agx_subject_exposure-promise = Where the subject sits, in EV from mid-gray: the curve turns around it.
tool-dynamic_range-control-agx_output_white-promise = The brightest level the picture can reach, as a share of white. Lower it for a softer, grayer white.
tool-dynamic_range-control-agx_saturation-promise = Makes colors paler (lower) or richer (higher) after the curve.
tool-dynamic_range-preset-agx_colour_style-label = Color style
tool-dynamic_range-preset-agx_colour_style-full = Color style
tool-dynamic_range-preset-agx_colour_style-option-unmodified-promise = No fade, hue shift or restore: colors go through the curve as they are
tool-dynamic_range-control-agx_restore_all-promise = How much of the saturation the fades took out is brought back after the curve, for all colors at once.
tool-dynamic_range-control-agx_hue_back_all-promise = How much of the hue shifts made before the curve is undone after it, for all colors at once.
tool-dynamic_range-control-agx_colour_adjustments-label = Color adjustments
tool-dynamic_range-control-agx_colour_adjustments-full = Color adjustments
tool-dynamic_range-control-agx_base_primaries-promise = The color space the fades and hue shifts above are made in. Working profile follows the Input Color Profile tool.

# The Sigmoid method's words that American English spells differently (docs/tools/sigmoid.md).
tool-dynamic_range-control-sigmoid_contrast-promise = How steep the curve is around middle gray. Higher is punchier, but highlights and shadows clip sooner; lower keeps more of both.
tool-dynamic_range-control-sigmoid_bright_colours-label = Bright colors
tool-dynamic_range-control-sigmoid_bright_colours-full = Bright colors
tool-dynamic_range-control-sigmoid_bright_colours-promise = Fade to white lets bright colors pale as they near white; Keep color holds their color and applies the curve to their brightness only.
tool-dynamic_range-control-sigmoid_bright_colours-option-keep_colour = Keep color
tool-dynamic_range-control-sigmoid_base_primaries-promise = The color space the fades and hue shifts above are made in. Working profile follows the Input Color Profile tool.
tool-dynamic_range-control-sigmoid_output_white-promise = The brightest level the picture can reach, as a share of the display’s white. Lower it for a softer, grayer white; above 100 % for an HDR display.

## Input color profile

tool-input_colour_profile-title = Input Color Profile
    .search = input color profile
tool-input_colour_profile-control-input_profile-promise = How the camera's raw colors are interpreted. The photo's own matrix is the usual choice; another profile changes how every color looks.
tool-input_colour_profile-control-input_profile-option-standard_colour_matrix = Standard color matrix
tool-input_colour_profile-control-working_profile-promise = The color space all later tools calculate in. Fixed at linear Rec2020 RGB, the one they are built for.
tool-input_colour_profile-control-gamut_clipping-promise = Clips colors that fall outside the chosen space, very bright ones included. Leave it off unless very saturated lights, such as blue LEDs, show black or odd pixels.

## Output color profile

tool-output_colour_profile-title = Output Color Profile
    .search = output color profile
tool-output_colour_profile-control-export_profile-promise = The color space of the exported file. sRGB suits screens and the web.

## White balance

tool-white_balance-picker-spot-promise = Make an area neutral: drag over something white or gray
tool-white_balance-cursor-spot-how = Click something that should be white or gray, or drag over an area of it.
tool-white_balance-preset-light_presets-option-picked_area-promise = Drag over something that should be white or gray.
tool-white_balance-preset-light_presets-option-calibration_reference-promise = Sets the camera's reference light (normally daylight, D65) and leaves the scene's light to Color Calibration.
tool-white_balance-preset-light_presets-option-from_colour_calibration = From Color Calibration
tool-white_balance-preset-light_presets-option-from_colour_calibration-promise = The light is set in Color Calibration. To set it here again, choose From White Balance there.
tool-white_balance-unavailable-handed_over = The light is set in Color Calibration. These values only prepare the raw for demosaic.
tool-white_balance-unavailable-no_matrix = Needs a color profile for this camera; none is available yet.
tool-white_balance-warning-white_balance_applied_twice-promise = The light is corrected twice, here and again by Color Calibration's own light, so colors can come out off.
tool-white_balance-warning-not_prepared_for_colour_calibration = Not prepared for Color Calibration
tool-white_balance-warning-not_prepared_for_colour_calibration-promise = Color Calibration follows these multipliers, but the raw is not prepared for it, so colors come out off. Fix prepares it.
tool-white_balance-action-fix-promise = Turns on Prepare for Color Calibration so the light is corrected once. Colors change; Undo brings them back. Leave it if these multipliers were measured on a D65 screen.
tool-white_balance-control-emerald-promise = How strongly the fourth channel (emerald) of a four-color sensor is boosted.
tool-white_balance-control-light-option-high_temp_mercury_vapor = High temp. mercury-vapor
tool-white_balance-control-light-option-sodium_vapor_fluorescent = Sodium-vapor fluorescent
tool-white_balance-control-light-option-high_temp_mercury_vapor_fluorescent = High temp. mercury-vapor fluorescent
tool-white_balance-preset-light_presets-listed-high_temp_mercury_vapor = High temp. mercury-vapor
tool-white_balance-preset-light_presets-listed-sodium_vapor_fluorescent = Sodium-vapor fluorescent
tool-white_balance-preset-light_presets-listed-high_temp_mercury_vapor_fluorescent = High temp. mercury-vapor fluorescent
tool-white_balance-control-prepare_for_colour_calibration-label = Prepare for Color Calibration
tool-white_balance-control-prepare_for_colour_calibration-full = Prepare the photo for Color Calibration
tool-white_balance-control-prepare_for_colour_calibration-promise = Lets Color Calibration set the final white balance. These multipliers then only prepare the raw for demosaicing. Leave on; turn off only for values measured on a D65 screen.

## Rotate and perspective


## Lens correction

tool-lens_correction-description = Corrects the lens’s distortion, color fringes and dark corners, from the corrections the raw carries.
tool-lens_correction-control-corrections-promise = Which flaws to correct: distortion (bent lines), color fringes and dark corners, alone or together.
tool-lens_correction-control-distortion-promise = Fine-tunes the straightening of bent lines and the removal of color fringes. 1 applies the correction as stored, 0 none, above 1 more.
tool-lens_correction-control-fine_tune_tca_red-promise = Fine-tunes the correction of the red color fringe towards the edges. 1 applies it as stored, 0 none.
tool-lens_correction-control-fine_tune_tca_blue-promise = Fine-tunes the correction of the blue color fringe towards the edges. 1 applies it as stored, 0 none.
tool-lens_correction-control-focal_length-promise = The focal length, in millimeters, that the correction is worked out for. It should match the zoom setting of the shot; type it in if the photo records none.
tool-lens_correction-control-distance-promise = The distance to the subject, in meters, that the vignetting correction is worked out for. It changes little unless the shot was close up, so leave it as it is.
tool-lens_correction-control-tca_override-promise = Replaces the lens profile’s correction of color fringes with the values of TCA red and TCA blue. Turn it on when the profile leaves fringes at the edges.
tool-lens_correction-control-radius-promise = How far from the middle the correction stays off. Raise it to leave more of the center as it is.
tool-lens_correction-unavailable-monochrome = A monochrome photo has no color fringes to correct.

## Orientation

tool-orientation-action-rotate_90_anticlockwise-label = Rotate 90° counterclockwise
tool-orientation-action-rotate_90_anticlockwise-full = Rotate 90° counterclockwise
    .toolbar = Rotate left
    .menu = Rotate 90° Counterclockwise
tool-orientation-action-rotate_90_anticlockwise-promise = Turns the photo a quarter turn counterclockwise. Use it when the photo shows on its side.
tool-orientation-cursor-rotate_90_anticlockwise-how = Click the photo to rotate it 90° counterclockwise.

## Exposure

tool-exposure-setting-picker_target-option-middle_grey = Middle gray
tool-exposure-setting-lightness-promise = How bright the picked area ends up, from 0 % (black) to 100 % (white); 50 % is middle gray (CIE L*)
tool-exposure-picker-exposure-promise-middle_grey = Make an area middle gray
tool-exposure-picker-exposure-hint-middle_grey = Make an area middle gray

## Color calibration

tool-colour_calibration-title = Color Calibration
    .search = color calibration|channel mixer|white balance|monochrome
tool-colour_calibration-control-light-promise = The light the scene was lit by, which the tool turns into white. Choose the camera's, a standard light, a temperature or a custom color; From White Balance follows that tool.
tool-colour_calibration-control-fluorescent_type-promise = Which standard fluorescent tube (F1 to F12) lit the scene. The list gives each one's color temperature and color quality.
tool-colour_calibration-control-led_type-promise = Which standard LED light (B1 to B5, BH1, RGB1, V1, V2) lit the scene. The list gives each one's color.
tool-colour_calibration-control-x-promise = The light's color as its CIE 1931 x coordinate. Hue and Chroma give the same light in simpler terms.
tool-colour_calibration-control-y-promise = The light's color as its CIE 1931 y coordinate. Hue and Chroma give the same light in simpler terms.
tool-colour_calibration-control-hue-promise = The color of the light that becomes white, as an angle round the color wheel. Set it to the color of the cast you want to remove.
tool-colour_calibration-control-chroma-promise = How strongly colored the light is. 0 is a neutral light; a higher value removes a stronger cast.
tool-colour_calibration-control-gamut_compression-promise = Pulls back colors too intense to show, such as neon and stage lights.
tool-colour_calibration-control-clip_out_of_range_colours-label = Clip out-of-range colors
tool-colour_calibration-control-clip_out_of_range_colours-full = Clip out-of-range colors
tool-colour_calibration-control-clip_out_of_range_colours-promise = Cuts off the colors the adaptation can push outside the range the photo can hold (negative RGB values). Cutting can shift hues.
tool-colour_calibration-readout-cct-swatch = This is the color of the scene light before chromatic adaptation. This color will be turned into pure white by the adaptation.
tool-colour_calibration-picker-reference-promise = Measure the reference color from an area of this photo.
tool-colour_calibration-warning-white_balance_applied_twice-promise = The light is corrected twice, in White Balance and again here, so colors can come out off. Show Tool opens White Balance, where Fix is.
tool-colour_calibration-setting-picker_target-promise = The color the picked area is made to become: neutral gray, a color you set, or a color measured on another photo.
tool-colour_calibration-collapsible-colourfulness = Colorfulness
tool-colour_calibration-setting-picker_target-option-colour = Color
tool-colour_calibration-setting-target_chroma-promise = How colorful the picked area becomes; 0 is gray
tool-colour_calibration-setting-target_lightness-promise = How light the target color is, from 0 (black) to 100 (white), CIE L*. A pick changes an area's color, not its lightness.
tool-colour_calibration-setting-target_hue-promise = The hue, as an angle round the color wheel, that the picked area is given.
tool-colour_calibration-setting-picker_target-option-neutral-promise = The picked area becomes neutral gray
tool-colour_calibration-control-red_balanced-promise = Rescales the three weights to add up to 1, so mixing changes colors without changing the brightness of grays.
tool-colour_calibration-control-green_balanced-promise = Rescales the three weights to add up to 1, so mixing changes colors without changing the brightness of grays.
tool-colour_calibration-control-blue_balanced-promise = Rescales the three weights to add up to 1, so mixing changes colors without changing the brightness of grays.
tool-colour_calibration-control-colourfulness_red-full = Colorfulness, red
tool-colour_calibration-control-colourfulness_red-promise = Raise it to make colors with a lot of red richer, lower it to make them duller. Their brightness stays.
tool-colour_calibration-control-colourfulness_green-full = Colorfulness, green
tool-colour_calibration-control-colourfulness_green-promise = Raise it to make colors with a lot of green richer, lower it to make them duller. Their brightness stays.
tool-colour_calibration-control-colourfulness_blue-full = Colorfulness, blue
tool-colour_calibration-control-colourfulness_blue-promise = Raise it to make colors with a lot of blue richer, lower it to make them duller. Their brightness stays.
tool-colour_calibration-control-colourfulness_balanced-full = Colorfulness, balanced
tool-colour_calibration-control-colourfulness_balanced-promise = Offsets the three weights so they average 0, which keeps the photo's overall colorfulness.
tool-colour_calibration-control-brightness_red-promise = Raise it to brighten colors with a lot of red, lower it to darken them.
tool-colour_calibration-control-brightness_green-promise = Raise it to brighten colors with a lot of green, lower it to darken them.
tool-colour_calibration-control-brightness_blue-promise = Raise it to brighten colors with a lot of blue, lower it to darken them.
tool-colour_calibration-control-black_and_white_balanced-promise = Scales the gray's three weights so they add up to 1, keeping the photo's brightness.
tool-colour_calibration-collapsible-calibrate_with_colour_checker = Calibrate with a color checker
tool-colour_calibration-setting-chart-full = Color checker chart
tool-colour_calibration-setting-chart-promise = Which color checker chart you photographed: its maker and model.
tool-colour_calibration-setting-optimise_for-label = Optimize for
tool-colour_calibration-setting-optimise_for-full = Colors the color checker favors
tool-colour_calibration-setting-optimise_for-promise = Which colors the calibration matches best. Neutral colors give the lowest average color error (ΔE), saturated colors the lowest worst-case error.
tool-colour_calibration-setting-optimise_for-option-neutral = Neutral colors
tool-colour_calibration-setting-optimise_for-option-saturated = Saturated colors
tool-colour_calibration-setting-optimise_for-option-skin = Skin and soil colors
tool-colour_calibration-setting-optimise_for-option-foliage = Foliage colors
tool-colour_calibration-setting-optimise_for-option-sky = Sky and water colors
tool-colour_calibration-setting-patch_scale-full = Color checker patch scale
tool-colour_calibration-setting-patch_scale-promise = How much of each patch is read, from its center: less where the chart's frame is loose or casts shadows.

## Tone equalizer


## Color balance (docs/tools/colour-balance.md)

tool-colour_balance-title = Color Balance
    .search = color balance rgb|offset power slope|cdl|color grading|contrast|hue|vibrance|saturation
tool-colour_balance-description = Grades color: tints the shadows, mid-tones and highlights separately, each picked out by its zone, and sets the whole photo's vibrance, saturation and brightness. Reach for it to give a photo its color mood.
tool-colour_balance-tab-colour_grading = Color grading
tool-colour_balance-control-vibrance-promise = Raises or lowers colorfulness mostly in dull colors and spares vivid ones. Raise it to liven a flat photo.
tool-colour_balance-control-chroma-promise = Raises or lowers colorfulness across the whole photo, keeping lightness.
tool-colour_balance-control-saturation-promise = Adds or removes the same amount of saturation from every color, across the whole photo.
tool-colour_balance-control-brightness-promise = Brightens or darkens the colors of the whole photo; each keeps its saturation.
tool-colour_balance-control-chroma_shadows-promise = Makes colors richer or duller in the shadows, keeping their lightness.
tool-colour_balance-control-chroma_mid_tones-promise = Makes colors richer or duller in the mid-tones, keeping their lightness.
tool-colour_balance-control-chroma_highlights-promise = Makes colors richer or duller in the highlights, keeping their lightness.
tool-colour_balance-control-saturation_shadows-promise = Makes shadow colors more or less saturated, in proportion to how saturated each already is.
tool-colour_balance-control-saturation_mid_tones-promise = Makes mid-tone colors more or less saturated, in proportion to how saturated each already is.
tool-colour_balance-control-saturation_highlights-promise = Makes highlight colors more or less saturated, in proportion to how saturated each already is.
tool-colour_balance-control-brightness_shadows-promise = Brightens or darkens the shadows, more where a color is already bright.
tool-colour_balance-control-brightness_mid_tones-promise = Brightens or darkens the mid-tones, more where a color is already bright.
tool-colour_balance-control-brightness_highlights-promise = Brightens or darkens the highlights, more where a color is already bright.
tool-colour_balance-control-hue_shift-promise = Turns every color round the color wheel by the same angle, keeping lightness. Small values give a subtle shift; 180° swaps each color for its opposite.
tool-colour_balance-control-contrast-promise = Raises or lowers contrast around the gray set by Contrast pivot, without shifting colors.
tool-colour_balance-control-global_hue-promise = The color of the tint added to every tone.
tool-colour_balance-control-global_chroma-promise = How strongly every tone is tinted with that color.
tool-colour_balance-control-shadows_hue-promise = The color of the tint added to the shadows.
tool-colour_balance-control-shadows_chroma-promise = How strongly the shadows are tinted with that color.
tool-colour_balance-control-mid_tones_hue-promise = The color of the tint added to the mid-tones.
tool-colour_balance-control-mid_tones_chroma-promise = How strongly the mid-tones are tinted with that color.
tool-colour_balance-control-highlights_hue-promise = The color of the tint added to the highlights.
tool-colour_balance-control-highlights_chroma-promise = How strongly the highlights are tinted with that color.
tool-colour_balance-control-saturation_formula-promise = Which color model decides how saturation is measured. UCS 22 is the newer one, JzAzBz the older.
tool-colour_balance-control-mid_tones_centre-label = Mid-tones center
tool-colour_balance-control-mid_tones_centre-full = Mid-tones center
tool-colour_balance-control-mid_tones_centre-promise = The tone, from black to white, where the shadows and highlights zones meet and the mid-tones zone is centered.
tool-colour_balance-control-contrast_pivot-promise = The gray that Contrast leaves unchanged, as a percentage of white.
tool-colour_balance-picker-global_hue-promise = Sets the tint to the opposite of the picked area's color, to cancel a cast. Ctrl-click, Cmd-click on the Mac, takes the area's own color.
tool-colour_balance-picker-shadows_hue-promise = Sets the tint to the opposite of the picked area's color, to cancel a cast. Ctrl-click, Cmd-click on the Mac, takes the area's own color.
tool-colour_balance-picker-mid_tones_hue-promise = Sets the tint to the opposite of the picked area's color, to cancel a cast. Ctrl-click, Cmd-click on the Mac, takes the area's own color.
tool-colour_balance-picker-highlights_hue-promise = Sets the tint to the opposite of the picked area's color, to cancel a cast. Ctrl-click, Cmd-click on the Mac, takes the area's own color.
tool-colour_balance-picker-contrast_pivot-promise = Sets Contrast pivot from the brightness of an area you pick. Contrast then leaves that gray unchanged.

## Color equalizer

tool-colour_equalizer-title = Color Equalizer
    .search = color equalizer|color zones|hsl
tool-colour_equalizer-control-range_shift-promise = Slides all eight color ranges round the color wheel together, so each catches slightly different hues.
tool-colour_equalizer-control-curve_smoothing-promise = How smoothly a hue shift blends into the neighboring color ranges. Higher values blend more gradually; lower values make sharper transitions.
tool-colour_equalizer-control-follow_colour_areas-label = Follow color areas
tool-colour_equalizer-control-follow_colour_areas-full = Follow color areas
tool-colour_equalizer-control-hue_radius-promise = How far around each pixel the hue is judged. Raise it where hues vary a lot over short distances or color noise is strong. Very large values can leave halos.
tool-colour_equalizer-control-saturation_threshold-promise = How colorful an area must be for the changes to reach it. Lower it to include dull areas; raise it to keep changes to colorful ones.

## Curves

tool-curves-description = Reshapes the photo’s tones and colors with curves, brightening or darkening any range of them. Reach for it to fine-tune contrast or tint a range of tones.
tool-curves-control-luma-promise = Moves each tone up (brighter) or down (darker) to where you draw the curve. Keeps colors. A straight line leaves the photo untouched.
tool-curves-control-rgb-promise = Applies the same curve to red, green and blue, so colors get richer where you add contrast. A straight line leaves the photo untouched.
tool-curves-control-luma_curve_shape-promise = How the curve runs between its points. Smooth is the smoothest but can oscillate when points are close; Balanced avoids that but is less smooth; No overshoot never goes beyond the neighboring points.
tool-curves-control-rgb_curve_shape-promise = How the curve runs between its points. Smooth is the smoothest but can oscillate when points are close; Balanced avoids that but is less smooth; No overshoot never goes beyond the neighboring points.
tool-curves-control-red_curve_shape-promise = How the curve runs between its points. Smooth is the smoothest but can oscillate when points are close; Balanced avoids that but is less smooth; No overshoot never goes beyond the neighboring points.
tool-curves-control-green_curve_shape-promise = How the curve runs between its points. Smooth is the smoothest but can oscillate when points are close; Balanced avoids that but is less smooth; No overshoot never goes beyond the neighboring points.
tool-curves-control-blue_curve_shape-promise = How the curve runs between its points. Smooth is the smoothest but can oscillate when points are close; Balanced avoids that but is less smooth; No overshoot never goes beyond the neighboring points.
tool-curves-control-luma_middle_grey_in_centre-label = Middle gray in the center
tool-curves-control-luma_middle_grey_in_centre-full = Luma middle gray in the center
tool-curves-control-luma_middle_grey_in_centre-promise = Puts middle gray at the center of the graph, giving the shadows and mid-tones more room. Switching it does not change the photo.
tool-curves-control-rgb_middle_grey_in_centre-label = Middle gray in the center
tool-curves-control-rgb_middle_grey_in_centre-full = RGB middle gray in the center
tool-curves-control-rgb_middle_grey_in_centre-promise = Puts middle gray at the center of the graph, giving the shadows and mid-tones more room. Switching it does not change the photo.
tool-curves-control-channels_middle_grey_in_centre-label = Middle gray in the center
tool-curves-control-channels_middle_grey_in_centre-full = Channels’ middle gray in the center
tool-curves-control-channels_middle_grey_in_centre-promise = Puts middle gray at the center of the red, green and blue graphs, giving the shadows and mid-tones more room. Switching it does not change the photo.
tool-curves-control-preserve_colours-label = Preserve colors
tool-curves-control-preserve_colours-full = Preserve colors in the Luma curve
tool-curves-control-preserve_colours-promise = Keeps each pixel's color while the Luma curve changes its tone.

## Levels

tool-levels-description = Sets where black, middle gray and white fall, stretching the photo’s tones or shifting its mid-tones, on luminance or on each color channel. Reach for it to bring a flat photo to life or to correct a color cast.
tool-levels-control-luma_black-promise = The tone that becomes black; anything darker turns black too. Keeps colors.
tool-levels-control-luma_grey-label = Gray
tool-levels-control-luma_grey-full = Luma gray
tool-levels-control-luma_white-promise = The tone that becomes white. Keeps colors.
tool-levels-control-red_grey-label = Gray
tool-levels-control-red_grey-full = Red gray
tool-levels-control-green_grey-label = Gray
tool-levels-control-green_grey-full = Green gray
tool-levels-control-blue_grey-label = Gray
tool-levels-control-blue_grey-full = Blue gray
tool-levels-control-preserve_colours-label = Preserve colors
tool-levels-control-preserve_colours-full = Preserve colors in the Luma levels
tool-levels-control-preserve_colours-promise = Keeps each pixel's color while the Luma levels change its tone.
tool-levels-picker-grey-label = Gray
tool-levels-picker-grey-full = Pick gray
tool-levels-picker-grey-promise = Sets Gray from a spot of the photo, in the shown tab’s channel.
tool-levels-picker-grey-what = Click a spot to make its tone middle gray.
tool-levels-picker-grey-what-touch = Tap a spot to make its tone middle gray.
tool-levels-picker-fit_area-promise = Sets black and white to the darkest and brightest tones of an area you draw, and gray halfway, in the shown tab’s channel. Esc to stop.
tool-levels-picker-whole_photo-promise = Sets black and white to the photo’s darkest and brightest tones, and gray halfway, in the shown tab’s channel.

## Grain


## Vignetting

tool-vignetting-control-size-promise = How far from the center the vignette starts. Raise it to keep more of the photo clear.
tool-vignetting-control-feather-promise = How wide the fade is between the clear center and the full vignette. Raise it for a softer edge.
tool-vignetting-control-saturation-promise = Drains color from the edges when negative, adds it when positive.
tool-vignetting-control-horizontal_centre-label = Horizontal center
tool-vignetting-control-horizontal_centre-full = Horizontal center
tool-vignetting-control-horizontal_centre-promise = Moves the middle of the vignette left or right of the photo's center. Use it to follow an off-center subject.
tool-vignetting-control-vertical_centre-label = Vertical center
tool-vignetting-control-vertical_centre-full = Vertical center
tool-vignetting-control-vertical_centre-promise = Moves the middle of the vignette up or down from the photo's center.

## What each tool and utility is for (docs/gui.md, The header's tooltip)

tool-highlight_reconstruction-description = Keeps clipped highlights from turning magenta and tries to recover their color. Reach for it when the brightest areas look flat or tinted.
tool-highlight_reconstruction-control-method-promise = How the color of clipped highlights is rebuilt. Inpaint opposed restores it from the colors the sensor still recorded.
tool-demosaic-description = Turns the sensor’s mosaic of red, green and blue into full-color pixels. Usually left as it is: change it when fine detail shows mazes or false color.
tool-demosaic-control-method-promise = How the sensor's pattern is turned into color pixels.
tool-dynamic_range-description = Fits the scene’s wide range of light into what a screen or print can show, so highlights roll off smoothly and colors look natural. Two methods: Sigmoid, the simpler, and AgX, inspired by Blender’s.
tool-dynamic_range-control-method-promise = Which tone mapper turns the scene’s light into the picture: Sigmoid is the simpler, AgX gives finer control of highlights and colors
tool-input_colour_profile-description = Takes the camera’s colors into the color space every later tool works in. Usually left at the camera’s own matrix.
tool-output_colour_profile-description = Converts the finished picture into the colors of the file you export. Usually left at sRGB, which suits screens and the web.
tool-white_balance-description = The color of the light the photo was taken in, so white comes out white. Color Calibration follows it unless you set the light there.
tool-exposure-description = Brightens or darkens the photo as if you had exposed it differently in the camera, keeping its colors. Usually the first tool to reach for.
tool-exposure-control-exposure-promise = Brightens (+) or darkens (−) the whole photo, as if exposed differently in the camera, keeping colors and contrast. Raise it when the photo looks dark.
tool-exposure-control-black_level_correction-promise = Recovers clipped near-black colors when lowered slightly. Do not use it to deepen blacks: use Black point in Dynamic Range with AgX.
tool-exposure-setting-picker_target-promise = What the picker aims for when you pick an area: a middle gray, a lightness you set, or the brightness of an area from another photo.
tool-colour_calibration-description = Sets the color of the light, mixes the color channels, or turns the photo black and white as film would. Reach for it to remove a color cast.
tool-haze_removal-description = Removes haze and fog, bringing back contrast and color in distant parts of the scene. Reach for it on landscapes that look washed out.
tool-primaries-description = Shifts the red, green and blue the photo's colors are built from, which moves every color made of them. Reach for it for broad, smooth color grading.
tool-primaries-control-red_purity-promise = Makes colors built from red more saturated (+) or paler (−).
tool-primaries-control-green_purity-promise = Makes colors built from green more saturated (+) or paler (−).
tool-primaries-control-blue_purity-promise = Makes colors built from blue more saturated (+) or paler (−).
tool-primaries-control-tint_hue-promise = The color that grays and whites are tinted towards. It changes nothing while Tint purity is 0.
tool-primaries-control-tint_purity-promise = How strongly grays and whites take the tint's color.
tool-soften-control-saturation-promise = How colorful the glow is. Lower it for a more muted glow.
tool-vignetting-description = Darkens or lightens the photo towards its edges, as a lens does. Reach for it to draw the eye to the center.
tool-scopes-description = Shows how the photo’s tones and colors are spread: histogram, waveform, RGB parade or vectorscope. Reach for it to judge exposure and color as you edit.

## The Metadata tool.

tool-metadata-fact-colour_space-label = Color space
tool-metadata-fact-colour_space-none = The camera recorded no color space
tool-metadata-fact-date_digitised-label = Date digitized
tool-metadata-fact-date_digitised-none = The camera recorded no date digitized
tool-metadata-fact-colour_labels-label = Color labels
tool-crop-cursor-crop-how = Drag a corner or edge to resize; Shift resizes about the center, keeping the proportions. Drag inside to move; Shift moves only vertically, { $command } only horizontally. Right-click resets the frame to the largest the aspect allows.
