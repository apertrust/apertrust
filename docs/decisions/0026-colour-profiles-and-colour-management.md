# 0026. Colour profiles and colour management

## Context

How does Apertrust turn camera RGB into its working space and the working space into an output profile exactly as darktable does?

- Which profile do operations that gamut-map against the output see?
- How do the picture and the interface reach a display that may be wide-gamut or HDR?

darktable builds its profiles with lcms2, a C library ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)). eframe's painter draws egui straight into the window's surface, the photo inside it through the viewport's paint callback, with no step between the last draw and the present.

## Decision

**colorin** builds darktable's camera profile as darktable does, and the linear Rec2020 working profile, in `apertrust-color`. The camera profile is the inverse of the camera matrix ([0024](0024-the-cameras-data-in-the-image-context.md)) reduced to its primaries' chromaticities with darktable's D65 as white. Each is built as lcms builds it, Bradford-adapted to D50. The two D65s differ in the fifth decimal, so the adaptations are reproduced, not cancelled. One matrix takes camera RGB to the working space, after temperature's late correction (the camera's D65 multipliers over the coefficients temperature applied) where temperature ran and asks for it ([0027](0027-both-of-darktables-white-balances.md)).

**For an image that is not a raw** (planned, [0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)), colorin takes the file's own profile by darktable's `reload_defaults` chain:

1. its embedded ICC profile (PNG's cICP before it, AVIF's and HEIF's after it);
2. else an LDR image's EXIF colour space;
3. else sRGB for an LDR image;
4. else its own matrix (EXR, Radiance);
5. else linear Rec709.

The profile is read with moxcms. A matrix-shaper profile becomes darktable's tone curves sampled at 65,536 points and its colorants in one matrix. A LUT-based one becomes a 3D table over the encoded input. darktable runs lcms2's transform on the CPU instead.

**colorout** takes the working space to the output profile the same way (sRGB by default; linear Rec2020 and linear Rec709 ported), then applies sRGB's curve itself, where darktable interpolates a table. Neither has continuous parameters, so neither exports derivatives.

**The pipe's output profile is in the image context** as matrices: `ImageContext::output_profile`, an `OutputProfile` of `rgb_to_xyz_d50` and `xyz_d50_to_rgb`, f32 by rows, as darktable's `matrix_in` and `matrix_out`.

- colorout reports it through `Operation::output_profile(params)`, which the planner collects from every instance before any `prepare`; the last that answers gives the pipe's profile.
- A plan without colorout gets `None`, the working profile. A profile without a matrix gives sRGB's matrices, as darktable puts sRGB's in place of one.
- Operations that gamut-map against the output (filmic rgb's v6 and v7, AgX's "export profile") read it; neither `defaults(image)` nor a tool's binding does.

**The pipe's input profile goes to a tool's pick** as its RGB to XYZ D50, f32 by rows, darktable's `matrix_in` of `pipe->input_profile_info`, which colorin sets from its `type` (`dt_ioppr_set_pipe_input_profile_info`).

- colorin reports it through `Operation::input_profile(params, image)`, from the same function its `prepare` reads camera RGB through: the camera's matrix for the matrix types, the profile's RGB to XYZ D50 for the others, with or without gamut clipping. `None` where colorin renders no profile.
- The session asks the instances the plan plans as a tool picker measures, the last that answers giving the pipe's profile, and hands it to the pick in `Reading::input_profile`; `None` without colorin. Exposure's picker reads its area through it, so a pick follows the profile the edit chose. It does nothing with none, as darktable's returns with no input profile. A colour raw with no matrix, whose profile colorin does not render, gives none too.
- It stays out of the image context: no operation's `prepare` reads it.

**Which profile each pipe uses:**

- **An export:** the edit's profile, or the export's chosen one, which overrides colorout's `type` for that export only, never the edit (planned with the export dialog's profile and the CLI's). AgX's "export profile" then reads the edit's own profile, as darktable's does.
- **The viewport and stills:** the edit's output profile, never the display's, so the screen soft-proofs the export and the viewport computes what the export does. The app converts colorout's output to the display on the way to the screen (below). Until it converts from any profile, the Output colour profile tool lets an edit choose only sRGB.
- **The scopes** are counted from the frame in the output profile, never the display's, so a display's profile changes none of them.
- **The live frame's gamut mark:** colorout marks only the live frame's plans (`ImageContext::marks_gamut`, set by the session's live context). It writes 1 in the pixel's fourth channel where a channel of its linear output is below 0, a colour the output profile can't hold, and 0 elsewhere, with the colour unchanged. The Viewer's Out of gamut overlay reads it. An export's, a thumbnail's and a still's parameters keep their bytes and cache keys, and the scopes and pickers read the same RGB.

**Display colour, in two tiers behind one abstraction:**

1. **App-managed**, the baseline, X11 included (built, from `display.profile`): the app converts on the way to the screen, never the engine or the pipe, into the 8-bit surface eframe configures. Its two places, below, cover the whole window.
2. **System-managed** where the OS supports it (Phase 7): linear float16 tagged with its colour space, the compositor mapping it to the display, the only route to HDR and EDR headroom. FP16 scRGB on Windows; `CAMetalLayer` with rgba16Float in extended linear Display P3 on macOS; the Wayland colour-management protocol where the compositor supports it.

**The app-managed conversion** (built):

- **The transform,** `DisplayTransform` in `apertrust-color`, from moxcms: perceptual intent, black-point compensation off, as darktable's display transform; a 3D LUT over sRGB-encoded values, 33³, measured against 65³ when built. The photo's source is the edit's output profile, the interface's sRGB.
- **No transform** where the display is sRGB or none is known, judged by the LUT (every cell within 0.5/255 of its input): nothing runs, and the output is identical to the unconverted one.
- **The photo:** in the viewport's shader, after the viewport's filter and before it encodes. The LUT is read from a storage buffer and interpolated in the shader, tetrahedral or trilinear, never by hardware filtering, whose precision differs between GPUs (the reason of [0016](0016-geometry-for-operations-that-move-pixels.md)).
- **The interface and every image egui draws:** one egui context plugin per window. Its `egui::Plugin::output_hook` converts every shape's colours with `epaint::shape_transform::adjust_colors`, each unpremultiplied, converted and premultiplied again. It also converts each texture of `textures_delta` as it is uploaded, the font atlas skipped (its coverage is white, tinted by the shape's colour, which is converted). It is registered on the main window's context and on every dialog window's.
- **A paint callback** converts its own pixels with one shared WGSL function, the viewport's photo among them; eframe's clear colour is converted where the app gives it.
- **A change of profile** builds the new transform off the UI thread and swaps it in before a frame's run, so no frame is half old, half new. Texture caches (icons, thumbnails, the opening picture) fold a generation number into their keys and upload again.
- **Blending happens in the display's encoding.** So partly covered edges of saturated colours and translucent overlays may differ by up to about 5/255 from a compositor's conversion of the final frame. An example is sRGB red at 50% over black on an 8-bit Display P3 display: green 0.100 against 0.080. The photo's own pixels are exact: the callback draws them with no blend.
- **Its cost,** only while a transform is set, measured at 4K ([gui.md](../gui.md#display-colour)):
  - the hook takes 0.09 ms a frame on the UI thread of a Ryzen 7 8845HS, so converted text needs no cache. It takes 26 ms for each 1024 × 1024 thumbnail uploaded;
  - the shader takes nothing measurable on an RTX 5060 and 5.7 ms on lavapipe;
  - on an Apple M4 the hook takes 0.09 to 0.11 ms and a thumbnail 18 to 26 ms, and the shader's cost is within its wall clock's noise.

`apertrust-display`, an FFI crate, reaches the native layer where wgpu does not: today `tag_window` tags the Mac's Metal layer sRGB or Display P3 every frame, since wgpu leaves it untagged and macOS would show it unmanaged. Interface colours are authored in sRGB and converted when the surface is extended-linear.

**Colour management is moxcms**, pure Rust, validated against lcms2 in CI on a corpus of profiles; lcms2 is never compiled in or shipped.

**Golden cases with an output profile:** darktable-cli renders with `--icc-type` set to it, the plan appends colorout of that type, and both sides are decoded from that profile to linear Rec2020 for ΔE2000.

## Options considered

- Lab between colorin and colorout, as darktable has it: only rounds.
- A colour management library at run time for two matrices and a curve.
- lcms2 as the default or a shipped fallback.
- The engine reading colorout's parameters by id, or the client choosing the profile: either can disagree with colorout.
- For the input profile, Exposure's pick repeating colorin's rule in `apertrust-tools`, or reading Input colour profile's choice as another tool's published fact (decision 107). The first is a second copy of the profiles' matrices, and the second a fact that is a choice rather than a number.
- The display profile in the viewport, as darktable's darkroom has it: differs between displays and from the export.
- For the gamut mark, an sRGB curve that keeps the sign in the live frame: the scopes and pickers read that frame and would change; or the mark in every viewport pipe: thumbnails' cache keys would change.
- The working profile everywhere: up to 10 ΔE2000 from darktable's sRGB export with filmic's gamut mapping.
- A single display path: no HDR, or no X11.
- **The display conversion at each source** (theme colours on the CPU, images as they are uploaded, the photo in its shader): about 32 files compute colours outside the theme, each converted by hand. A missed one shows only on a wide-gamut display, silently.
- **A last full-window pass** (egui into an offscreen texture, one LUT pass to the surface): exact blending and nothing to miss. But eframe's painter, and the dialog windows' `egui_wgpu::winit::Painter`, render straight into the surface texture. So it needs a painter of Apertrust's own for every window and the main window off eframe, or a patched egui-wgpu. It costs about 1 ms of GPU time and a 16-bit offscreen target each frame at 4K. Left for Phase 7's extended-linear surfaces, if egui-wgpu gains a hook after its last pass.
- **The photo and thumbnails only:** the colour widgets (hue bars, swatches, a picker's patches) would not match the photo.

## Consequences

- The raw stage and colorin match darktable to a mean under 4e-7 on the raws whose decoders and matrices agree.
- Before an edit can choose another output profile, the display path converts from the edit's profile.
- **The display's profile** comes from a setting first, `display.profile`: `system`, or an ICC file's path, which wins. `system` asks the system through `apertrust-display`'s one entry, `ScreenWatch`, for one of three answers, each followed as the screen changes: the system converts the window, so no transform; the screen's ICC profile, converted to; or unknown, sRGB. Built on Wayland, X11 and Windows; macOS answers unknown, sRGB, which ColorSync converts (below).
- **Where the system already converts the window,** the app must not convert again: Windows with Auto Color Management or HDR on, and on Wayland a compositor that offers colour management; an X server never converts.
- **On Wayland,** through `wp_color_management_v1`: a compositor that offers the protocol is taken as converting the window from its sRGB. The window's surface is described as sRGB by the Vulkan driver, or left undescribed, which the protocol has a compositor take as sRGB. So converting in the app too would convert twice. With no colour manager, unknown: sRGB. Whether Mutter converts to a profile assigned to the screen is not yet verified, and a hand check on a Display P3 screen settles it. The app never describes a window's surface: the Vulkan driver takes its colour-management object for the swapchain, and a second is a protocol error that ends the connection.
- **On X11,** for the RandR monitor the window's centre lies on:
  - colord's default profile for its output over D-Bus first, since the output's name is unambiguous where the atoms' numbers are not;
  - else the root window's `_ICC_PROFILE` or `_ICC_PROFILE_n` by the ICC Profiles in X specification;
  - none, sRGB.

  It is read again when a profile atom changes and when the window moves to another monitor. An X server never converts, so the window is never tagged. Under XWayland the screen is unknown, sRGB.
- **On Windows,** for the monitor the window is mostly on:
  - Where Windows' advanced colour is active there (Automatic colour management, a wide colour mode or HDR, read from the display configuration), Windows converts the window from its sRGB, so no transform.
  - Otherwise WCS's default profile for the monitor, in the scope Colour Management sets for it, else `GetICMProfileW`'s for its device context, Windows' own sRGB profile counting as none; none, sRGB.
  - It is read again when the window moves to another monitor, at the system's display and settings broadcasts, and once a second, since a profile assigned in Colour Management sends no message.
- **macOS:** wgpu 30 configures an sRGB surface's Metal layer with no colour space, which Apple documents as not colour-matched. So an untagged eframe window is not converted by ColorSync: another raw editor on egui and wgpu reports previews more saturated on a P3 screen than its exports in Preview. `tag_window` tags each window's layer sRGB every frame, and ColorSync converts it, so the app's transform is none. On an M4's Display P3 panel a pure sRGB red reads (234, 51, 35) in Digital Color Meter's native values, in the main window, a dialog window and after a resize, where an unconverted window would read (255, 0, 0). An ICC file set as `display.profile` there converts the window a second time: the same red reads (215, 69, 50).
- The kittest snapshots run the plugin, since it sits on the context: with no transform they are unchanged, and a snapshot with a Display P3 profile shows the interface and the photo converted.
- An export writes darktable's sRGB profile as lcms2 saves it ([0056](0056-export-as-an-engine-job.md)).
