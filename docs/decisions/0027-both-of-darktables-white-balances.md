# 0027. Both of darktable's white balances

## Context

darktable balances white in two modules: white balance, over the raw-stage `temperature` before demosaic, and color calibration, whose CAT tab adapts the scene's illuminant after input colour. Its scene-referred workflow runs both, the first at the camera's reference and the second doing the adaptation. Two tools for one task confuse people, but the first pass mirrors darktable ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), and improvements come after the migration.

## Decision

**White balance is darktable's white balance module over `temperature`, and Colour calibration is darktable's color calibration with every tab, the CAT tab first, owning every `channelmixerrgb` parameter.** No deviation is recorded.

**The defaults are darktable's scene-referred ones.** An unedited colour raw runs both: temperature "as shot to reference" where the camera has a matrix ("as shot" without), so demosaic and highlight reconstruction see the as-shot balance and colorin's late correction returns the image to the camera's D65 reference; then Colour calibration with As shot, adapting under CAT16, the camera's illuminant snapped to a daylight or Planckian light within 0.005 in darktable's UCS, as `reload_defaults` snaps it ([0022](0022-pipeline-order-and-the-default-pipeline.md)).

**White balance** (id `temperature`):

- Its controls are darktable's parameters: `red`, `green`, `blue`, `various` (emerald, four-colour sensors only, not ported) and `preset`.
- **Settings**, a preset row over all five: as shot, camera reference, as shot to reference; from image area turning on its picker ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)); user modified writing the coefficients darktable's panel remembers, and the label when nothing matches within darktable's 1e-5.
- **Temperature** (1901 to 25000 K) and **Tint** (0.135 to 2.326), a lossless view of the coefficients through darktable's model: the camera's matrix, black-body or CIE daylight spectra over the CIE 1931 observer, tint dividing Y. Written back normalised to green 1 as darktable's `_temp_tint_callback` does, the inverse bisected to convergence so it round-trips ([0031](0031-views-and-curves-of-the-same-stored-values.md)). Unavailable without the camera's matrix.
- The closed Channel coefficients group. Background only, no Auto.
- **The camera's presets** (planned): darktable's `wb_presets.json` through the image context ([0024](0024-the-cameras-data-in-the-image-context.md)). Settings lists its five, a heading with the camera's maker and model, then the photo's presets in the file's order. An edit stores a camera preset in `preset` by darktable's name, a permanent id (a kelvin preset `kelvin_5000`); the binding writes the operation's `preset` as a sixth option, `camera`, its late correction off. **Finetune**, −9 to 9 mired with a step of 1 and the matched preset's tunings as its hard range, is the Settings row's tuning, addressed like a control and never stored; an option applies at the tuning the values show, interpolated between bracketing entries as darktable does.

**Colour calibration's CAT tab**, in darktable's `gui_init` order: the adaptation, unavailable with the illuminant "as shot in camera"; the readout row, the CCT, the light's colour and its picker ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)); the illuminant (darktable's nine), its F or LED source, its temperature (1667 to 25000 K, soft 3000 to 7000), or a custom light's hue and chroma (a lossless view of `x` and `y`, chroma soft 100 and hard 300); gamut compression (0 to 12, soft 4); clip negative RGB from gamut; the closed area colour mapping group. Every illuminant row, the readout row's too, is hidden with adaptation none. Chroma's reach widens the operation's `x` to −0.1 to 1.2 and `y` to 0.0001 to 2, `prepare` scaling the pair back where its sum passes 0.9999. Its R, G, B, Colourfulness, Brightness and Grey tabs are darktable's too.

**Follow writes:** where darktable's GUI writes other parameters with a control, the tool gives them through `ProcessingTool::follow` in the same change ([0031](0031-views-and-curves-of-the-same-stored-values.md)): an illuminant, its source or temperature writing `x`, `y` and the temperature; hue or chroma writing the temperature; a coefficient, temperature or tint writing `preset` user modified, which turns the late correction off; `preset` set or reset to as shot, camera reference or as shot to reference writing that option's four coefficients, as `_preset_tune_callback` does. White balance's user-modified coefficients, darktable's `mod_coeff`, are mirrored in the session, one memory per open photo, never in the edit or its history, as darktable's GUI keeps them: as the photo opens, the defaults' four coefficients, not set; as the tool is redrawn, the four the edit holds, set, but only where its label reads user modified or the memory is set already; as a coefficient, Emerald, temperature or tint moves, the four the move leaves, set; a reset of the tool or the edit redraws it. Settings' user modified writes them back (`ProcessingTool::remember` and `recall`). The rest of darktable's session memory, the last daylight and Planckian temperatures, is not mirrored.

**Follow writes on another tool's action:** where darktable's GUI writes a module's parameters after another module's button, as Orientation's four buttons call crop's `_crop_handle_flip` through the handler crop registers (`flip.c:511-523`, `crop.c:1235-1250`), the following tool lists the actions it follows, `ProcessingDefinition::follows_actions`, each an `ActionRef { tool, action }` naming another tool's action, never its own, which `ProcessingDefinition::check` refuses; and it gives its writes through `ProcessingTool::after_action`, pure, from its own values and the photo before the action, `None` by default. It writes only its own controls, so each parameter keeps one owning tool ([0004](0004-tools-for-people-operations-for-algorithms.md), [0028](0028-tools-bound-to-operations.md)), and the acting tool knows nothing of the tools that follow it. They run where the action runs, its button, its key or a menu item, in the same change: a step of each tool in one batch, the acting tool's first, which one Undo takes back. A following tool that is off follows nothing, since a write would turn it on. Only the action is followed: a reset of the acting tool, or a write of its control by a command or a script, runs none, as darktable calls the handler from the buttons alone. Crop follows Orientation's four turns.

**The trouble messages** are darktable's, computed by the session from both tools' values: "white balance applied twice" on White balance and "white balance tool error" on Colour calibration while Colour calibration adapts and `temperature` is off the camera's reference.

**Not mirrored:** the hidden Finetune slider's last value and the narrowing of its track within a session; a preset's fourth channel; the two preset entries above the operation's 8, refused. Mirrored and reported upstream: darktable's dead daylight fallback, under which camera reference stays 1, 1, 1 for a camera without a matrix.

## Options considered

- A single White balance driving Colour calibration's illuminant, the raw-stage balance hidden at the camera's reference: a deviation from darktable, and its reason, keeping raw-stage drags rare, does not outweigh mirroring.
- The camera's own illuminant as a custom one, never snapped: an unedited photo would depart from darktable's.
- Temperature with the as-shot coefficients and Colour calibration added at the first step: a raw-stage change and a jump.
- Storing temperature and tint, or the camera preset as darktable's list position: the light stored twice, or a position that means another preset on another camera.
- Finetune as a lossless view or a stored control: its inverse needs the preset, and it would duplicate the coefficients.
- Mirroring the rest of darktable's session memory, the last daylight and Planckian temperatures: hidden state behind no option of its own.
- User modified never applied, its coefficients not kept: an option darktable offers drawn disabled for good.
- Orientation's actions writing Crop's margins themselves: a parameter with two owners, and Orientation knowing Crop's controls.
- The session following a change of the acting tool's control, as `follow` does: a reset or a script's write of the orientation would move the frame too, which darktable's never does.

## Consequences

- A White balance drag restarts at the mosaic and reruns the raw stage and demosaic at full resolution: on the M4 about 40 ms a frame at 10 MP and 240 ms at 61 MP before the rest. A spike times the drag; if it misses, demosaic's speed is the first engine performance work. Demosaic at reduced size while dragging stays ruled out ([0012](0012-planning-regions-scale-and-cache-points.md)).
- The whole-pipeline comparison writes Apertrust's Colour calibration parameters into darktable's history ([0062](0062-the-whole-pipeline-comparison.md)).
- Open: local white balance, which is Colour calibration's CAT on a layer ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)); the button bar, with the renderer.
