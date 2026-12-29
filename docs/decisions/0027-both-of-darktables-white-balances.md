# 0027. White Balance sets the light, Colour Calibration follows it

## Context

darktable balances white in two modules: white balance, over the raw-stage `temperature` before demosaic, and color calibration, whose CAT tab adapts the scene's illuminant after input colour. In the reference release, 5.6.2, its scene-referred workflow runs both, the first at the camera's reference and the second doing the adaptation, so the light is set in the second tool while the first shows a kelvin of its own. Two tools for one task confuse people.

darktable 5.8 makes its white balance module the place to set the light, color calibration following it ("from the white balance module"). So the split Apertrust wants comes from darktable itself: the processing stays darktable's ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), and only the page is Apertrust's own, a darktable tool with a page of Apertrust's own ([0131](0131-tones-a-tool-of-apertrusts-own.md), its first kind). That processing is on darktable's master, which has tagged only its development tag, 5.7.0; the rest of the project stays on the reference release, 5.6.2, until 5.8.0 is tagged ([0003](0003-the-reference-is-darktables-latest-stable-release.md)).

## Decision

**White Balance is where you set the light; Colour Calibration follows it, unless you choose a light there yourself.** The page always says which tool sets the light, and the other tool never shows a second, different kelvin.

**Two tools, each owning its operation.** White Balance is darktable's white balance over `temperature`, and Colour Calibration is darktable's color calibration over two tabs, Adaptation and Mixer, in place of darktable's seven, owning every `channelmixerrgb` parameter. No parameter changes tool ([0004](0004-tools-for-people-operations-for-algorithms.md), [0028](0028-tools-bound-to-operations.md)). An action writes only its own tool's parameters; where the other tool is needed, it opens that tool.

**The processing is darktable's.** It is 5.6.2's now, as built, below, but for `temperature` version 5 and `channelmixerrgb` version 4, built from master. The two tools' processing moves first, ported from darktable's master at commit 19b8bd7bcd, ahead of 5.8.0's tag and of the rest of the project (the rest planned, [The move, from darktable's master](#the-move-from-darktables-master)). At 5.8.0's tag it is checked against the release with everything else ([0003](0003-the-reference-is-darktables-latest-stable-release.md)).

**Only the page is Apertrust's own:** names, row order, what shows where, readouts, tooltips, Tint's sign and scale, and painted tracks. Tools stay compact: explanations go in tooltips, results are one-line readouts, and only important warnings sit inline. Four pieces of the page are built over 5.6.2, and the first view, Light's list, Prepare for Colour Calibration, the handed-over and doubled states and Light's list without a colour matrix with them; Auto is planned ([The page](#the-page)).

### The processing now, darktable 5.6.2's

**The defaults are darktable's scene-referred ones.** An unedited colour raw runs both:

- temperature As shot, with the late correction where the camera has a matrix (master's, 5.6.2's "as shot to reference"; without it, "as shot"). So demosaic and highlight reconstruction see the as-shot balance, and colorin's late correction returns the image to the camera's D65 reference;
- then Colour Calibration with As shot, master's From White Balance. It adapts under CAT16 from the light of the coefficients White Balance applied, unsnapped, as master's `reload_defaults` sets it (5.6.2's snapped the camera's illuminant to a daylight or Planckian light within 0.005 in darktable's UCS) ([0022](0022-pipeline-order-and-the-default-pipeline.md)).

**White Balance** (id `temperature`):

- Its controls are darktable's parameters: `red`, `green`, `blue`, `various` (emerald, four-colour sensors only, not ported), `preset` and, master's, `late_correction`, its control Prepare for Colour Calibration in the Raw multipliers group.
- **Light**, a preset row over the coefficients and `preset`, its picker ◎ at its end: As shot, writing the late correction too; Pick an area… turning on its picker ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)); the camera's presets; Custom, writing the coefficients darktable's panel remembers; and Calibration reference after a separator. Its label is master's: the mode.
- **Temperature** (1901 to 25000 K) and **Tint**, a lossless view of the coefficients through darktable's model: the camera's matrix, black-body or CIE daylight spectra over the CIE 1931 observer, tint dividing Y. Written back normalised to green 1 as darktable's `_temp_tint_callback` does, the inverse bisected to convergence so it round-trips ([0031](0031-views-and-curves-of-the-same-stored-values.md)). Unavailable without the camera's matrix.
- The closed Raw multipliers group, darktable's channel coefficients. Background only.

**Colour Calibration's Adaptation tab**, darktable's CAT tab, with its rows in this order:

- Light (darktable's nine illuminants and master's From White Balance);
- the readout row, the light's colour as a square, the CCT and its picker ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md));
- the light's own rows, its F or LED source, its temperature (1667 to 25000 K, soft 3000 to 7000), or a custom light's hue and chroma (a lossless view of `x` and `y`, chroma soft 100 and hard 300);
- the adaptation (Method), unavailable with the illuminant "as shot in camera" or From White Balance;
- gamut compression (0 to 12, soft 4);
- clip negative RGB from gamut;
- the closed Picker group, in place of darktable's area colour mapping group (item 10 below).

Every illuminant row, the readout row's too, is hidden with adaptation none. Chroma's reach widens the operation's `x` to −0.1 to 1.2 and `y` to 0.0001 to 2, `prepare` scaling the pair back where its sum passes 0.9999.

**Colour Calibration's Mixer tab** holds darktable's R, G, B, Colourfulness, Brightness and Grey tabs as six collapsible groups, Red, Green, Blue, Colourfulness, Brightness and Black & white, in darktable's order, closed at first. Each remembers whether it is open and is marked with a dot while closed and set. Their rows, controls and processing are darktable's. The colour checker's group sits last on the Adaptation tab.

**Follow writes:** where darktable's GUI writes other parameters with a control, the tool gives them through `ProcessingTool::follow` in the same change ([0031](0031-views-and-curves-of-the-same-stored-values.md)):

- an illuminant, its source or temperature writing `x`, `y` and the temperature;
- hue or chroma writing the temperature;
- a coefficient, temperature or tint writing `preset` user modified, the late correction kept, as master's `_update_preset` keeps it;
- `preset` set or reset to as shot or camera reference writing that option's four coefficients, as `_preset_tune_callback` does.

White Balance's user-modified coefficients, darktable's `mod_coeff`, are mirrored in the session, one memory per open photo, never in the edit or its history, as darktable master's GUI keeps them:

- as the photo opens and as the tool is reset: forgotten, not set;
- as the tool is redrawn: the four the edit holds, set, but only where its label reads user modified or the memory is not set yet, so Undo and Redo keep it;
- as a coefficient, Emerald, temperature or tint moves: the four the move leaves, set;
- a reset of the edit redraws it.

Settings' user modified writes them back (`ProcessingTool::remember` and `recall`). The rest of darktable's session memory, the last daylight and Planckian temperatures, is not mirrored.

**Follow writes on another tool's action:** where darktable's GUI writes a module's parameters after another module's button, as Orientation's four buttons call crop's `_crop_handle_flip` through the handler crop registers (`flip.c:511-523`, `crop.c:1235-1250`), the following tool:

- lists the actions it follows, `ProcessingDefinition::follows_actions`, each an `ActionRef { tool, action }` naming another tool's action, never its own, which `ProcessingDefinition::check` refuses;
- gives its writes through `ProcessingTool::after_action`, pure, from its own values and the photo before the action, `None` by default.

It writes only its own controls, so each parameter keeps one owning tool ([0004](0004-tools-for-people-operations-for-algorithms.md), [0028](0028-tools-bound-to-operations.md)), and the acting tool knows nothing of the tools that follow it. They run where the action runs, its button, its key or a menu item, in the same change: a step of each tool in one batch, the acting tool's first, which one Undo takes back. A following tool that is off follows nothing, since a write would turn it on. Only the action is followed: a reset of the acting tool, or a write of its control by a command or a script, runs none, as darktable calls the handler from the buttons alone. Crop follows Orientation's four turns.

**darktable 5.6.2's trouble messages are not mirrored:** "white balance applied twice" and "white balance module error" are replaced by the doubled state's warnings, built.

### The move, from darktable's master

Ported from darktable's master at commit `19b8bd7bcdd8cb3547fb06415c540f1d32babf01` (`5.7.0+2603~g19b8bd7bcd`), `temperature` version 5, what White Balance applied in the image context, off a plain skip and `channelmixerrgb` version 4 built, the rest planned. The official nightly build of that commit is published by darktable as its `nightly` pre-release. The rest of the project stays on the reference release, 5.6.2, until 5.8.0 is tagged ([0003](0003-the-reference-is-darktables-latest-stable-release.md)).

- **What moves:** `temperature` and `channelmixerrgb` whole, and of colorin and highlight reconstruction only what reads White Balance's applied coefficients (darktable's `pipe->wb`). Their other changes on master (colorin's version 8 and DNG forward matrix, highlight reconstruction's version 5 and its inpaint opposed fixes) wait for 5.8.0 with every other module.
- **The port specs** of `temperature` and `channelmixerrgb` name the commit in their headers, and their manifests' provenance names it, `release` its version and `commit` the hash; colorin's and highlight reconstruction's specs name it for the part that moved.
- **Their golden references** are rendered by a second darktable-cli, darktable's official nightly build of that commit ([0103](0103-golden-references-from-darktables-official-build.md)). Its version is in a constant of its own beside `REFERENCE_VERSION`, which the harness checks and keys its cache by, so the two never mix. These references serve the moved operations' own cases and the raw stage's checks of White Balance's new states. darktable publishes only the latest nightly, replacing it each night, so each machine keeps its copy of the build. A machine without it takes the current nightly by moving the commit, as for a later fix below.
- **Every other check stays on 5.6.2,** the whole-pipeline exit test, `raw-run`, `raw-defaults` and the `--off` cases included: darktable's side gets the moved operations' parameters written as 5.6.2's equivalent versions ([0062](0062-the-whole-pipeline-comparison.md)). An unedited photo's As shot with the late correction is 5.6.2's "as shot to reference", and From White Balance a custom light at the coordinates it resolves to, under CAT16; White Balance off is `temperature` on at coefficients 1 and user modified. The equivalences hold for every state an unedited photo and the `--off` cases reach. A state with no 5.6.2 equivalent, user coefficients with the late correction, is checked only against master or, through `raw-run --reference next`, 5.8.0 ([0166](0166-lens-correction-ported-from-darktable-5-8-0.md)), with highlight reconstruction off on both sides, since the newer inpaint opposed fixes are not ported.
- **At 5.8.0's tag,** the move to the release ([0003](0003-the-reference-is-darktables-latest-stable-release.md)):
  - re-checks these specs against the tag with the port-module skill's steps for an upstream change, from this commit to the tag;
  - moves their provenance to the release;
  - re-renders their cases with 5.8.0's darktable-cli;
  - removes the equivalences.

  The second darktable-cli stays only while decision 74's masks still need a master build.
- **A later fix on master** to these modules before the tag is followed only by moving the commit: the specs, the decision and the constant name the new one, and the cases render again.

What the move ports:

- **`temperature` version 5** with `late_correction`, and its migration from version 4 as darktable's `legacy_params`: "as shot to reference" becomes As shot with `late_correction` on, the presets after it renumbered, every other preset with it off. As shot and Camera reference apply the photo's own coefficients, whatever the stored ones (`_own_coeffs`), and stored coefficients with no preset take their mode where they equal the photo's (`_params_mode`). A colour raw with a matrix starts at As shot with the late correction on; a monochrome raw applies nothing. Temperature steps by 1 mired, in White Balance and in Colour Calibration.
- **`channelmixerrgb` version 4**, its migration from version 3 adding an unset colour checker's frame (`checker_box`), carried with no control until the colour checker is built. Its default illuminant for a colour raw whose as-shot light resolves is "From the white balance module", not snapped to daylight or Planckian. It and As shot in camera force CAT16. Its light comes from the applied coefficients each run, through the D65 ones when White Balance did not prepare the photo, D50 where none resolves. As shot in camera too is resolved each run. Gamut compression at 1 is the plain distance, not a power. The lock is the page's.
- **colorin and highlight reconstruction** complete the late correction from the coefficients White Balance applied, D65 over applied, and only where White Balance ran, where 5.6.2 divides by the as-shot ones whenever the preset asks.
- **White Balance off** is a plain skip, coefficients 1 and no late correction, as every tool on by default off is ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)); 5.6.2's hand-off of the late correction while off is gone.
- **The image context carries what White Balance applied,** its coefficients, the D65 ones, the late correction and Camera reference, past colorin, as darktable's `pipe->wb` does ([0021](0021-the-operation-interface.md)). The session puts the same value, from the edit's instances, in the image context it hands the tools, so Colour Calibration's follow writes, readout and measure pick read the light the render reads, as darktable's GUI reads `dt_dev_get_gui_wb`.
- **Copy and paste follow darktable's:** As shot and Camera reference carry the mode, so each photo uses its own coefficients; presets, Custom, Auto and picks carry the numbers. A plain paste carries White Balance only between raws of one camera model, or between non-raws. Colour Calibration at From White Balance follows each photo's White Balance; with its own light, it carries the light. Planned: Copy Edit leaves White Balance out (`ProcessingDefinition::copy_safe`) until Copy Edit and Apply Edit check the camera.

### The page

**Built over 5.6.2:**

- **Tint shown as −100·ln(tint)**, `tint` darktable's ratio: −84 to +200, 0 neutral and + more magenta, step 1 (about darktable's 0.01), 0 decimals. A lossless view: nothing is stored under it.
- **Painted tracks:** Temperature's blue at the left to amber at the right, Tint's green to magenta, the colour alone saying which way, with no letters at the ends.
- **As shot named:** Temperature's and Tint's tooltips end with the photo's As shot value ("As shot: 5139 K"). As shot is their default, and a double-click returns there.
- **The Temperature Scale:** where a temperature sits along White Balance's and Colour Calibration's tracks follows a preference in ⋯, Two-Part (the default: even from 1901 to 7000 K over the left half, logarithmic to 25000 K over the right), Logarithmic or Even (darktable's). Each is written over 1901 to 25000 K, White Balance's track; Colour Calibration's shows part of that range, 3000 to 7000 K at rest, and takes the part of the scale over the span it shows, stretched to the track. It is kept in settings, never in the edit, and moves only where a value sits along the track, the handle and the track's colours with it: the range, the steps of 1 mired, typing and the photo are unchanged.

**With the move,** built but for Auto (3), which is planned:

1. **White Balance's first view** is Light, Temperature, Tint and a closed Raw multipliers group. The layout never jumps: there is no readout row and no Finetune. Light is darktable's Settings (`preset`), renamed, with the picker ◎ at its end making an area neutral. darktable's button bar goes: its buttons are Light's options and ◎.
2. **Light's list:** As shot; Auto; Pick an area…; under a heading with the camera's model, the camera's presets; Custom (darktable's user modified); a separator; Camera reference. From Colour Calibration is listed first, only in the handed-over state. In the session that made it, a pick reads "Pick an area…" and an Auto "Auto"; once history is read again both read Custom, as darktable relabels `spot`.
3. **Auto** runs auto adjust's estimator, the light along the daylight locus under which the most of the photo comes out grey ([0156](0156-auto-adjusts-light-grey-pixels-along-the-daylight-locus.md)), where darktable's is its "from image area" over its default box. It is one history step of source Auto, through the action `tool-white_balance-auto`, the processing unchanged. It is disabled, with its reason, where the estimator finds nothing grey.
4. **No Finetune.** A finetuned darktable preset is plain coefficients and reads as Custom, so darktable's edits import unchanged. Temperature gives the same steps in kelvin. **The camera's presets** come before the move: darktable's `wb_presets.json` through the image context ([0024](0024-the-cameras-data-in-the-image-context.md)), listed under the camera's model as the options Settings' row lists for the photo ([engine.md](../engine.md#a-photos-options)). Each writes its untuned coefficients and its id, as `_preset_tune_callback` does at a tuning of 0 (a kelvin preset `kelvin_5000`). Where the preset has no untuned entry to reach, it writes only its id, the coefficients kept as the callback keeps them. The binding writes the operation's `preset` as a sixth option, `camera`.
5. **Temperature** is darktable's coefficient model through the camera matrix (`temperature_tint`), 1901 to 25000 K, the only kelvin on screen.
6. **Tint**, as built above.
7. **As shot is never far away,** as built above.
8. **Raw multipliers** holds Red, Green and Blue (0 to 8, 3 decimals) and **Prepare for Colour Calibration** (`late_correction`), moved from darktable's first view, since only 5.6 edits and the D65-screen workaround turn it off. In Camera reference it is disabled, not hidden, its tooltip "Camera reference needs no preparation".
9. **The handed-over state,** while Colour Calibration adapts from a light of its own and no instance follows White Balance (5.8's `dt_dev_cat_overrides_wb`): Light reads From Colour Calibration; Temperature, Tint and the coefficients keep their numbers, disabled, their tooltip "The light is set in Colour Calibration. These values only prepare the raw for demosaic."; As shot, Custom and Camera reference stay enabled, and Auto, Pick an area…, the presets and ◎ are disabled. Light › From White Balance in Colour Calibration hands back; White Balance never writes Colour Calibration's illuminant, but its auto adjust hands the light back first, through Colour Calibration's own Light › From White Balance, a step of Colour Calibration in the auto adjust's change ([0143](0143-auto-adjust-a-wand-per-tool-and-one-toolbar-button-for-all.md)). Built.
10. **Colour Calibration's Adaptation tab:** Light first, then the readout row, then the light's rows, then Method. Illuminant's list, separated by group: From White Balance (5.8's "from the white balance module"), listed only for a colour raw with a matrix; As shot in camera; D, Planckian, A, E, F, LED and Custom; Same as pipeline (D50). While following White Balance the readout row reads "Following White Balance" with the light's swatch and ◎, no kelvin, the CCT in its tooltip. Method shows Best (CAT16), disabled, as 5.8 forces CAT16. ◎'s tooltip says before the click that a pick sets the light here and White Balance stops setting it. While owning a light, the rows and the CCT readout are darktable's.
    - **A Picker group, as Exposure's picker settings ([0088](0088-exposures-page-as-redesigned.md)),** in place of darktable's Area colour mapping group. It is collapsible, closed at first, at the end of the Adaptation tab before the colour checker, where darktable draws its section, its closed title marked while the target is not Neutral. It has no area mode, no input or target patches and no L, h and c lines. The picker on the readout row always corrects toward the group's Target, a choice, by darktable's `_auto_set_illuminant` unchanged. Its options:
      - **Neutral**, the default, darktable's default target, L 50 % and chroma 0;
      - **Colour**, showing **Lightness** (0 to 100 %), **Hue** (0 to 360°) and **Chroma** (0 to 128), darktable's three sliders;
      - **Reference**, a reference row with its own picker, which measures an area as darktable's measure mode does and keeps the result with the photo's name across photos, folders and restarts. With Reference chosen and none set, the readout row's picker is disabled, "Set a reference first, with the picker on the Reference row", and the session refuses its `On`.
    - **Include the Mixer** is the group's last row, for every target: darktable's Take channel mixing into account, renamed.
    - **The picker's tooltip says what a pick does,** by the target: "Make an area neutral", "Give an area hue 40°, chroma 20", "Match an area's hue and chroma to IMG_2041". A light changes an area's chromaticity, not its lightness, so the words promise hue and chroma alone, the target's Lightness still entering the correction as darktable's does. While following White Balance it adds that Colour Calibration then holds the light.
    - **Kept in settings, never in an edit** ([0043](0043-settings-and-apertrusts-folders.md)), `owner = "tool:colour_calibration"`, named by decision 136's rule: `tools.colour_calibration.picker_target` (`neutral`, the default, `colour`, `reference`), `target_lightness`, `target_hue`, `target_chroma`, `include_the_mixer`, and the reference's `reference_lightness`, `reference_hue`, `reference_chroma` and `reference_photo`, set and cleared together. The area mode's setting goes; an old key stays an unknown key.
    - **Calibrate with a colour checker** stays at the end, closed and drawn disabled, until the colour checker is built.
11. **The doubled state** cannot be reached from the first view on a camera with a colour matrix: every Light option and slider keeps `late_correction` on, as 5.8 sets it when leaving Camera reference. Only unchecking Prepare for Colour Calibration reaches it, and older edits, migrated with it off, render as saved. Without a colour matrix Prepare is off by default, as darktable's, so the warning shows from the first view unless the as-shot coefficients are the camera's reference ([white-balance.md](../tools/white-balance.md)). White Balance shows one warning row under Tint: "⚠ White Balance applied twice" when Colour Calibration owns the light, or "⚠ Not prepared for Colour Calibration" when it follows. Its end item is **Fix**, which checks Prepare for Colour Calibration in one step. Its tooltip is 5.8's caveat: "Turns on Prepare for Colour Calibration so the light is corrected once. Colours change; Undo brings them back. Leave it if these multipliers were measured on a D65 screen." Colour Calibration shows "⚠ White Balance applied twice" under Illuminant, with **Show Tool**. There is no dismiss button, and the warning is announced once as the photo opens. Built.
12. **Copy and paste,** as at the move above.
13. **The processing moves first,** from darktable's master, above.
14. **Without a colour matrix** Temperature and Tint are unavailable ("Needs a colour profile for this camera; none is available yet.") and Light offers As shot, Auto, Pick an area…, Custom and Camera reference. **On a monochrome raw** every row is disabled ("No white balance on a monochrome sensor"). Built, but for Auto.

**Not mirrored:** a camera preset's fourth channel. Mirrored and reported upstream: darktable's dead daylight fallback, under which camera reference stays 1, 1, 1 for a camera without a matrix.

## Options considered

- A single White Balance driving Colour Calibration's illuminant over 5.6.2, the raw-stage balance hidden at the camera's reference: a deviation of Apertrust's own in the processing, which darktable 5.8 makes needless.
- The page over 5.6.2's processing, kept until after the migration: the page would rest on "as shot to reference", which 5.8 removes.
- Waiting for 5.8.0's tag: the move and the page wait for a release whose processing is already on master, and the port would be checked against the tag in any case.
- The whole project's reference moved to master now: every ported module reviewed against a moving branch, the exit test's results reset and every reference rendered twice within weeks, for modules the move does not need.
- The moved operations' cases rendered by a darktable-cli built locally from the commit: a build [0103](0103-golden-references-from-darktables-official-build.md) refuses, its CPU loops compiled its own way.
- The whole-pipeline exit test rendered by master's darktable-cli: every other module would be compared with master's, whose colorin, highlight reconstruction and pipeline changed.
- Both tools as darktable's pages show them: two kelvins on screen for one light, the confusion this decision removes.
- darktable's Area colour mapping group kept as it is: an area mode with two meanings for one button. Its input and target patches say neither what a pick will do nor what it did, as decision 88 found Exposure's. Measure mode is the Reference row's picker under another name.
- The target's values kept in the edit: a target is how a person picks, not the photo's processing, which the illuminant the pick writes already holds.
- Finetune, as darktable has it: a row that appears and disappears with the preset, its steps Temperature's own in kelvin, and its inverse needs the preset.
- Tint in darktable's ratio, 0.135 to 2.326, above 1 green: a scale with no neutral middle and its sign against the usual one.
- darktable's button bar beside Light: the same options twice.
- Storing temperature and tint, or the camera preset as darktable's list position: the light stored twice, or a position that means another preset on another camera.
- Mirroring the rest of darktable's session memory, the last daylight and Planckian temperatures: hidden state behind no option of its own.
- User modified never applied, its coefficients not kept: an option darktable offers drawn disabled for good.
- Orientation's actions writing Crop's margins themselves: a parameter with two owners, and Orientation knowing Crop's controls.
- The session following a change of the acting tool's control, as `follow` does: a reset or a script's write of the orientation would move the frame too, which darktable's never does.

## Consequences

- A White Balance drag restarts at the mosaic and reruns the raw stage and demosaic at full resolution: on the M4 about 40 ms a frame at 10 MP and 240 ms at 61 MP before the rest. A spike times the drag; if it misses, demosaic's speed is the first engine performance work. Demosaic at reduced size while dragging stays ruled out ([0012](0012-planning-regions-scale-and-cache-points.md)).
- The whole-pipeline comparison writes Apertrust's Colour Calibration parameters into darktable's history ([0062](0062-the-whole-pipeline-comparison.md)).
- The plan, four steps: the decision and the page's built pieces; the camera's presets; the move, from darktable's master; the page at the move ([roadmap](../roadmap.md); [tools/white-balance.md](../tools/white-balance.md#build), its tasks).
- Colour Calibration's Picker group, built, reuses Exposure's pieces ([0088](0088-exposures-page-as-redesigned.md)): `Row::WhenSetting` for Colour's sliders and the Reference row, `Picker::words_by` for the tooltip, `ProcessingTool::picker_ready` for a Reference with none set, and `Settings` picking the last area again toward a changed target, as darktable's `_spot_settings_changed_callback` does in correction mode. `Row::Reference` names the reference's settings, L alone for Exposure, L, h and c here. `Row::Patches` and `pick::AreaMode`, which only Colour Calibration's group used, are gone; `ProcessingTool::group_active` marks the closed Picker group with a dot, in place of the title's "(active)". Its processing, C8 and the golden cases are unchanged.
- The golden harness gains a second darktable-cli for a commit of darktable's master, which the masks' cases use too ([0074](0074-masks-ported-from-darktables-master.md)).
- A preset row may list options of the photo's after its own. Each has an id that names it on this photo alone and a label of its own, a text shown as given or one of the tool's messages with whole numbers (`PresetRow::listed`, `ProcessingTool::listed`). These are the camera's presets here, Denoise (profiled)'s profiles after them. No edit stores a listed id, only the controls it writes. An option, listed or the row's own, may write only some of the row's controls, the others keeping their values ([engine.md](../engine.md#a-photos-options)).
- Later:
  - Auto on a selection (Photo › Auto › White Balance) with editing several photos, Phase 3.
  - Mixed light through layers with the same tools, and local white balance, Colour Calibration's CAT on a layer ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)), Phase 4.
  - The wands' light from an estimator of Apertrust's own is decision [0156](0156-auto-adjusts-light-grey-pixels-along-the-daylight-locus.md).
