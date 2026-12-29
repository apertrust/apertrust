# 0134. "Mask" names only a layer's mask; a tool's tonal map is Zones

## Context

In Apertrust a mask is a layer's mask: it decides where a layer applies, and the Mask photo mode edits it ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md), [0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)). darktable also uses "mask" inside its modules, for three other things:

- **A tonal map,** a smoothed picture of how bright each area is, which decides how much of the tool's effect each area gets:
  - the tone equalizer's exposure mask (its Masking tab, Mask exposure compensation, Mask contrast compensation, Mask quantisation, Display exposure mask and the "mask blending" presets);
  - colour balance rgb's luminance masks (its Masks tab, "isolate luminances", Mask middle-grey fulcrum and the show-mask buttons on its three weights);
  - diffuse or sharpen's "luminance masking threshold".
- **Another weighting map:** the colour equalizer's weighting by saturation, shown by the show-mask buttons on its saturation threshold and effect radius.
- **A view of what a control acts on,** under the same show-mask icon:
  - highlight reconstruction's clipped highlights, segments, candidates and added effect;
  - demosaic's dual-demosaic split, sharpened areas and overall radius;
  - filmic rgb's highlight reconstruction mask;
  - lens correction's applied vignette correction.

None of these is a selection: each is computed by the tool, and none is drawn or edited by the person. Calling them masks beside a layer's mask gives one word two meanings, and a tool's "Show mask" reads as the layer mask overlay. One word cannot name all three of darktable's uses: "Zones" fits the tonal map but not the saturation weighting or the clipping view.

## Decision

**One rule for every tool's page,** darktable's page ([0029](0029-a-tool-is-darktables-page.md)) and a page of Apertrust's own ([0131](0131-tones-a-tool-of-apertrusts-own.md)) alike:

1. **"Mask" names only a layer's mask** and the Mask photo mode. No tool's label, tab, group, tooltip, preset name, warning or button name says "mask". The rule is the interface's words: docs and code may still call darktable's feature its show-mask quads or mask display, and port specs keep the word where it names darktable's own code, as "module" names darktable's things.
2. **A tool's tonal map is Zones:** the tone equalizer's, colour balance rgb's luminance ranges and, if it is ever shown, the guide Tones places its sliders by. A tab or group darktable names for that map is named Zones. A page holds one thing named Zones:
   - the tone equalizer's page of Apertrust's own design has one page, the bands and Curve smoothing, and one group, Zones, an options group with every control of the zones, Fit zones and Show zones on its header ([0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md));
   - colour balance's page of Apertrust's own design has an options group, Tonal ranges, last under both its tabs, with its saturation formula, the ranges' graph and rows and White and pivot ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)).
3. **Every show-mask button is the same eye button,** a `View` end item ([0107](0107-packed-lines-one-line-row-with-end-items.md)), named "Show" and what it shows. Its tooltip says what it shows on the photo.
4. **Any other label names what it measures,** with no shared noun.
5. **Four tools speak photographers' words** ([0131](0131-tones-a-tool-of-apertrusts-own.md)):
   - the tone equalizer's page of Apertrust's own design;
   - colour balance's, whose page of Apertrust's own design takes them ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md));
   - the colour equalizer, whose page stays darktable's with its labels renamed;
   - AgX, whose page of Apertrust's own design takes them ([0141](0141-agxs-page-as-redesigned-tones-and-colours.md)).

   A label that names darktable's maths, a filter, an estimator, a filter's parameter, a fulcrum or a curve's geometry names its effect, its tooltip says the effect in a photographer's words ([0172](0172-tooltips-in-photographers-words-never-naming-darktable.md)). Every other tool keeps darktable's labels but for "mask" ([0029](0029-a-tool-is-darktables-page.md)).

The names:

| Tool | darktable | Apertrust |
| --- | --- | --- |
| Tone Equalizer | Masking (tab) | Zones (rule 2) |
| Tone Equalizer | Display exposure mask | Show zones |
| Tone Equalizer | Mask exposure compensation, Mask contrast compensation, Mask quantisation | Zone shift, Zone spread, Zone steps |
| Tone Equalizer | The wands (auto-adjust exposure and contrast) | Fit zones, on the page of Apertrust's own design |
| Tone Equalizer | The "mask blending" presets | Named by their result, chosen when presets come |
| Tone Equalizer, its own page (rule 5) | Preserve details: no, averaged EIGF, EIGF, averaged guided filter, guided filter | Preserve details: Off, Half, Full, Half, guided, Full, guided (an averaged filter is the geometric mean of no filter and the filter, so half its effect) |
| Tone Equalizer, its own page (rule 5) | Smoothing diameter, Edges refinement/feathering, Luminance estimator, Filter diffusion | Smoothing size, Follow edges, Brightness from (its options keep their names, each explained in its tooltip), Smoothing passes |
| Colour Balance RGB | Masks (tab) | Tonal ranges |
| Colour Balance RGB | Mask middle-grey fulcrum | Mid-tones centre |
| Colour Balance RGB | The show-mask buttons on the shadows, mid-tones and highlights weights | Show shadows, Show mid-tones, Show highlights |
| Colour Balance RGB (rule 5) | Luminance ranges, Threshold (sections) | Tonal ranges, White and pivot |
| Colour Balance RGB (rule 5) | White fulcrum, Contrast grey fulcrum | White point, Contrast pivot |
| Colour Balance RGB (rule 5) | Brilliance, in Global brilliance, the Perceptual brilliance grading section and its rows' full names | Brightness: it brightens or darkens each pixel, greys too, at constant saturation, "close to changing exposure" as darktable's manual says |
| Colour Balance RGB (rule 5) | Saturation formula: darktable UCS (2022) | UCS 22; JzAzBz (2021) keeps its name |
| Colour Balance RGB (rule 5) | The presets basic colorfulness: standard, natural skin, vibrant colors | Standard colour, Natural colour, Vibrant colour, the last two the names [0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md)'s built-in styles give them |
| Colour Equalizer | The show-mask buttons on Saturation threshold and Effect radius | Show weighting, Show changes |
| Colour Equalizer (rule 5) | The tabs hue, saturation and brightness | Hue, Saturation, Lightness: HSL's three words, the ones photographers know for a range of colours; each node's full name follows its tab, as "Red lightness" |
| Colour Equalizer (rule 5) | Lavender (the seventh node) | Purple |
| Colour Equalizer (rule 5) | Node placement | Range shift |
| Colour Equalizer (rule 5) | White level | White point |
| Colour Equalizer (rule 5) | Hue curve | Curve smoothing, the Tone Equalizer's word for the same job |
| Colour Equalizer (rule 5) | Use guided filter, Hue analysis radius, Contrast (the guided filter's) | Follow colour areas, Hue radius, Threshold sharpness; Saturation threshold and Effect radius keep their names |
| Colour Equalizer (rule 5) | The presets bleach bypass, Kodachrome 64 like, Kodak Portra 400 like, teal & orange | Bleach bypass, Kodachrome 64 look, Portra 400 look, Teal and orange, when presets come |
| AgX (rule 5) | The tabs settings and primaries | Tones, Colours |
| AgX (rule 5) | Auto tune levels; read exposure | Fit to photo; Match Exposure, in ⋯ |
| AgX (rule 5) | White relative exposure, Black relative exposure | White point, Black point |
| AgX (rule 5) | Shoulder power, Toe power | Highlight roll-off, Shadow roll-off |
| AgX (rule 5) | Slope, Lift, Brightness (look) | Gain, Shadow lift, Brightness, in Look |
| AgX (rule 5) | Pivot relative exposure, Pivot target output | Subject exposure, Subject brightness |
| AgX (rule 5) | Shoulder start, Toe start | Highlights start, Shadows start |
| AgX (rule 5) | Target white, Target black | Output white, Output black |
| AgX (rule 5) | Keep the pivot on the diagonal, Curve y gamma | Keep S-shape, Curve gamma |
| AgX (rule 5) | Dynamic Range scaling | Fit margin |
| AgX (rule 5) | Saturation, Preserve hue | Saturation, Keep hues |
| AgX (rule 5) | Reset primaries | Colour style |
| AgX (rule 5) | Disable adjustments | Colour adjustments, drawn inverted: on by default, its stored value darktable's |
| AgX (rule 5) | Before tone mapping, After tone mapping (sections) | Before the curve, After the curve |
| AgX (rule 5) | Red attenuation, Red rotation | Red fade, Red hue shift (green and blue alike) |
| AgX (rule 5) | Red purity boost, Red reverse rotation | Red restore, Red hue back (green and blue alike) |
| AgX (rule 5) | Master purity boost, Master rotation reversal | Restore all, Hue back all |
| AgX (rule 5) | Reverse all, Set from above | Reverse all, Copy from before |
| Highlight Reconstruction | The show-mask buttons on Clipping threshold, Combine, Candidating and Strength | Show clipping, Show segments, Show candidates, Show added detail |
| Demosaic | The show-mask buttons on Dual threshold, Contrast sensitivity and Corner boost | Show demosaic split, Show sharpened areas, Show radius |
| Filmic RGB | Display highlight reconstruction mask | Show reconstructed areas |
| Lens correction | Show applied optical vignette correction mask | Show vignette correction |
| Diffuse or sharpen | Luminance masking threshold | Luminance threshold |

Tooltips, header tooltips and the band graph's warnings follow the same rule. The tone equalizer's bands act on "the tones in the −3 EV zone", not "in the mask". Colour Balance rgb's header says each tonal range is picked out by its zone, not "by a soft mask".

**What does not change:**
- stored values and the operations' parameters;
- control ids and action ids follow the new labels ([0136](0136-ids-follow-the-interfaces-english-words.md));
- darktable's label paths in its shortcut files, mapped to the ids through each port's table;
- the meaning of `View` (one view across the edit, view state, never stored).

**Built:** the tone equalizer's words, with its page. Colour Balance's labels still say "mask", "fulcrum" and "brilliance" in `crates/ui/locales/*/tools.ftl`; they are renamed with its page's step 2 ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)). The colour equalizer's words are built, with their ids ([0136](0136-ids-follow-the-interfaces-english-words.md)): its tabs, nodes and options in Hue, Saturation and Lightness, Purple, Range shift and the rest of the table. They are in en-GB, en-US, Ukrainian and Polish, each tooltip giving the effect in a photographer's words. Its presets' names wait for the presets. AgX's words are built, with its page ([0141](0141-agxs-page-as-redesigned-tones-and-colours.md)) and their ids, in en-GB, en-US, Ukrainian and Polish. The `View` end items are named so as they are built.

## Options considered

- **Keep darktable's "mask" in tools.** It matches darktable's labels, but gives one word two meanings beside layers, and a tool's "Show mask" reads as the layer mask overlay.
- **Zones for every one of them.** It is wrong for the colour equalizer's saturation weighting and for the views of clipping, segments or sharpened areas, which are not zones of tone.
- **Tone map.** Taken by the tone mappers.
- **Map,** alone. Taken by the planned map of where photos were taken.
- **Zone exposure and Zone contrast** for the compensations: they read as brightening a zone and as the photo's contrast, which the bands and other tools do; shift and spread say what each does to the zones.
- **darktable's maths names on the tone equalizer's own page,** explained in tooltips: the page is the one a photographer new to the tool meets, and a filter's name says nothing of its effect.
- **Brightness map or luminance map.** Exact, but too long in compound labels in a 320-point panel ("Brightness map contrast compensation").
- **Guide.** The guided filter's word, which means nothing to a photographer.
- **Fulcrum** for colour balance rgb's white point, contrast pivot and mid-tones centre: darktable's maths word, which a photographer does not use.
- **Brilliance kept,** or **Colour brightness:** brilliance is an everyday word but not a photographer's, and a tone control elsewhere carries the same name with another meaning; colour brightness says greys stay put, which they do not.
- **darktable's labels kept on the colour equalizer.** Brightness, node placement, hue curve and the guided filter's words name its maths, where Hue, Saturation and Lightness are the words photographers know for a range of colours. Each tooltip says the effect in a photographer's words.
- **darktable's labels kept on AgX.** Relative exposure, pivot, toe, shoulder, attenuation, purity boost and rotation name the curve's and the primaries' geometry, where White point, Subject, roll-off, fade and restore name what a photographer sees. Each tooltip says the effect in a photographer's words.
- **One shared noun for every show button,** such as "Show affected areas". It hides what each one shows; naming the thing shown says it in two words.

## Consequences

- **Decision 29:** darktable's labels stay, but for the words this decision changes.
- **Decision 107:** a `View` shows on the photo what a control acts on, named by rule 3.
- **AGENTS.md and [standards/tools.md](../../standards/tools.md#words)** say "mask" names only a layer's mask, beside the rule on "module".
- **The tools' docs** (`docs/tools/tone-equalizer.md`, `colour-balance.md`, `colour-equalizer.md`, `agx.md`, `highlight-reconstruction.md`), `docs/tools/README.md`'s rule on quads, `docs/gui.md`'s `View` and planned rows, and the roadmap's Show mask item say what is decided.
- **The wireframe's** Simple tools frames use these words.
- **The agent kit's** `ui-conventions` and `tool-bindings` skills follow, once this lands.
