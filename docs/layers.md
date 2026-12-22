# Layers

## In short

Layers are how local edits work: each is a mask over tool adjustments, and each kind of operation has its place in the pipeline. The pipeline that expands layers into instances is [engine.md](engine.md); the tools a layer holds are [tools/README.md](tools/README.md)'s. Layers are planned for Phase 4 (decisions 34 and 74). Until then every tool acts on the background, and the plan is a linear chain ([engine.md](engine.md#the-default-pipeline)).

### Why layers

Masking uses layers. A layer is masked operation instances at their normal pipeline positions, not compositing on top of the finished image (decision 34). That keeps darktable's processing quality, since end-of-pipe compositing would be display-referred ([What a layer is](#what-a-layer-is)).

### The rules a change keeps

- **Layers are operation instances, never compositing.** The engine expands each layer into instances at the positions of the operations its tools drive; users, the UI and MCP see layers ([Sequencing](#sequencing)).
- **Order matters only at the same position.** At one pipeline position the background runs first, then layers bottom to top. Nowhere else does layer order matter ([Sequencing](#sequencing)).
- **Only adjusted controls create instances.** An untouched tool adds nothing to the plan ([Sequencing](#sequencing)).
- **One instance of each tool per layer.** Users get one instance of each tool, in a fixed pipeline order, with no reordering and no extra instances outside layers ([Instances and order](#instances-and-order)).
- **A mask's parts run top to bottom,** each changing what the parts above it made, from an empty mask. An empty mask changes nothing ([Masks](#masks)).
- **Range parts are read once per layer,** on the photo with Image's edits and no layer's, so no layer's mask depends on another layer's edits ([Masks](#masks)).
- **Mask shapes are stored in original image coordinates** and carried through geometry by the forward point maps; a raster mask is warped by the geometry's own kernel, never by hardware filtering (decision 16).
- **AI parts never recompute by themselves** on opening, after an update or on another computer ([Masks](#masks)).
- **Physics before the tone mapper, only the look after it.** Everything after the tone mapper is tied to one display range ([Scene and display domains](#scene-and-display-domains)).
- **A tool that is off is a no-op** whatever values it holds, as everywhere (decision 32).

### The parts of the area

| Name | What it is |
| --- | --- |
| Layer | A first-class object in the edit format and the session protocol: name, mask, opacity, blend mode, enabled flag, tool adjustments. |
| Image | The whole photo's edit, the layer under all others: no mask, no opacity, always on. |
| Part | One element of a mask: brush, gradient, path, range, depth, AI selection, Fill or another layer's mask. |
| Fill | A part covering the whole photo, from which other parts can be subtracted. A filled layer has one Fill part. |
| Retouch layer | A heal, clone or AI erase layer holding many spots, applied first, at camera RGB 20. |
| Instance | The operation instance the engine makes for one adjusted operation of one layer. |
| Photo mode Mask | Drawing a mask as a photo mode of the Mask kind (decision 124, planned). |

### How a layer is applied

- **How much applies:** each instance applies by the mask times the opacity, in each slider's own unit. At 50%, Exposure and the tone equalizer give half the stops, a curve goes halfway to straight, and the rest is mixed halfway in linear light. Each layer-capable operation declares which of the three it uses. A slider on a layer starts at zero.
- **Blend modes** are darktable's, for scene-referred work.
- **Global tools** (profile, lens, geometry, raw, grain, black and white) stay on Image, shown unavailable on a layer with the reason.
- **Colour calibration's adaptation** works on a layer only with a mask, stacked after Image's, and starts at no change.
- **Limits:** a notice past the count where editing slows, and a hard limit where the engine can no longer render within its memory budget. Both count brush strokes and AI parts as well as layers.

### Mask parts

A mask is a list of parts, darktable's Flexi model underneath, ported from darktable's master (decision 74): brush with optional edge-aware auto-masking, linear and radial gradients, paths, luminance and colour ranges, depth, AI selections, Fill and another layer's mask. Add is the maximum, Intersect the minimum, Subtract the mask times one minus the part. Feather and Edge refine the whole mask after its parts. Drawing uses the Layers section's buttons or the Mask cursors on the Toolbar's well, one state (decision 104; [cursors.md](cursors.md)).

### Heal, clone and erase

Retouch layers hold darktable's retouch module as layers, ported in Phase 4 and not in the first pass. They are listed between the adjustment layers and Image, run before exposure and every colour and tone edit, and move only among the retouch layers ([Retouch layers](#retouch-layers)).

### Before or after the tone mapper

An operation goes before the tone mapper if it models light or needs values above display white, and after it if its job is how the final image looks. Every operation keeps darktable's place (decision 22), except RGB curve and RGB levels, whose tools choose between two (decision 151). Grain and vignette are display-referred, after the tone mapper. Vignette works on layers too, and grain stays on Image. A layer may choose its own tone mapper, which replaces the background's within its mask, never stacked on it (decisions 33 and 34). [engine.md](engine.md#order) has every operation.

### Where its code lives

Layers are planned, so no module holds them yet. When they land:

- **`apertrust-engine`** expands layers into instances in the pipeline and carries them in the session ([engine.md](engine.md), [session-protocol.md](session-protocol.md)).
- **`apertrust-tools`** holds the tools a layer adjusts, bound to operation parameters ([tools/README.md](tools/README.md)).
- **Before changing it,** read [standards/tools.md](../standards/tools.md) for the tools, [standards/gpu.md](../standards/gpu.md) for the mask kernels, and [standards/darktable.md](../standards/darktable.md) for the masks' and retouch's port (decision 74).

### Built and planned

- **Built:** nothing. Every tool acts on the background.
- **Planned:** everything in this document, in Phase 4 ([roadmap.md](roadmap.md)). The Mask photo mode (decision 124) and a layer's own tone mapper (decision 33) are planned with it.
- **Open:** how a layer treats the first step of an operation the background also runs ([Sequencing](#sequencing)).

### Checking a change

- A layer's tools follow the invariants every tool holds: off is a no-op, held by a test (decision 32), and image quality is judged by golden-image ΔE2000 tests ([standards/testing.md](../standards/testing.md)).
- A stress test of 15 layers, 100 brush strokes and 5 AI parts on a 60 MP image, on the M4, the RTX 5060 and lavapipe, is planned.

## Details

### Status

**Planned,** Phase 4 (decisions 34 and 74). Until then every tool acts on the background, and the plan is a linear chain ([engine.md](engine.md#the-default-pipeline)).

**Built:** nothing yet.

**Planned:**

- layers and masks, with the parts listed under Masks, in Phase 4;
- retouch layers, with darktable's retouch ported from darktable's master (decision 74);
- a Mask photo mode (decision 124);
- a layer's own tone mapper (decision 33).

### What a layer is

Masking uses layers, and a layer is masked operation instances at their normal pipeline positions, not compositing on top of the finished image (decision 34, Phase 4). That keeps darktable's processing quality; end-of-pipe compositing would be display-referred.

- **A first-class object** in the edit format and the session protocol: name, mask, opacity, blend mode, enabled flag, tool adjustments. The engine expands it into instances; users, the UI and MCP see layers.
- **Order** matters only where two layers adjust the same operation. The layers panel shows this, rather than implying a stack.
- **Image** is the whole photo's edit, the layer under all others: no mask, no opacity, always on.
- **How much applies:** each instance applies by the mask times the opacity, in each slider's own unit. At 50%, Exposure and the tone equalizer give half the stops (−2 EV gives −1 EV, where darktable's linear mix would give −0.68 EV). A curve goes halfway to straight. The rest is mixed halfway in linear light, as darktable mixes. Each layer-capable operation declares which of the three it uses. A slider on a layer starts at zero.
- **Blend modes:** darktable's, for scene-referred work: normal, the arithmetic ones, the red, green and blue channels, lightness and chromaticity.
- **Global tools** (profile, lens, geometry, raw, grain, black and white) stay on Image, as in commercial layer-based editors, shown unavailable on a layer with the reason.
- **Colour calibration's adaptation** works on a layer only with a mask, stacked after Image's. It corrects what remains inside the mask, starting at no change, as darktable's second, masked colour calibration does for mixed light.
- **Limits:** a notice appears past the count where editing slows. A hard limit applies only where the engine can no longer render within its memory budget. Both count brush strokes and AI parts as well as layers.
- **Performance:** a stress test of 15 layers, 100 brush strokes and 5 AI parts on a 60 MP image, on the M4, the RTX 5060 and lavapipe.

### Masks

A mask is a list of **parts**, darktable's Flexi model underneath, ported from darktable's master (decision 74).

- **Parts:** brush with optional edge-aware auto-masking, linear and radial gradients, paths, luminance and colour ranges, depth (by distance from the camera), AI selections (subject, sky, background, people, a clicked object), **Fill** (the whole photo), and another layer's mask.
- **Top to bottom:** each part changes the mask the parts above it made, from an empty mask. Add is the maximum, Intersect the minimum, Subtract the mask times one minus the part; each part can be inverted, and parts are dragged to reorder. So a brush can paint back what a range cut out.
- **An empty mask changes nothing.** New Filled Layer and Fill Mask give a layer a Fill part, from which other parts can be subtracted.
- **Feather and Edge** refine the whole mask after its parts: a blur and a guided filter. An overlay shows the mask on the photo, and the layer's row a thumbnail of it.
- **AI parts** keep their request (model, class or clicked point) and their raster in `.apdata`. Copied, synced or applied by a style, they are recomputed once per photo, all together. An edit on this computer that changes what is under one recomputes it in the same undo step. They never recompute by themselves on opening, after an update or on another computer: there a raster that no longer matches is marked, with Update. A brush that fixes an AI part is a part of its own, which a recompute keeps.
- **Range parts are read once per layer** on the photo with Image's edits and no layer's at a reference point, scene-linear after colour calibration. The tone equalizer, at darktable's camera RGB 24.0 (decision 22), comes before that point, as exposure does. The result is reused as a raster mask by every instance in the layer. So the mask looks the same whatever tools the layer holds, and no layer's mask depends on another layer's edits. Operations before the reference point run once without layers to produce it; that result rarely changes while editing layers and caches well. Per-tool evaluation stays as an advanced option.
- **Drawn** from the Layers section's buttons or the Mask cursors on the Toolbar's well: Brush, Linear gradient, Radial gradient, AI object and Path (decision 104; [cursors.md](cursors.md)). It is one state: a part's button pressed chooses its cursor, and the cursor chosen shows the button on. Each stroke or shape is one step on the chosen layer's mask.
- **A Mask photo mode** (decision 124, planned): drawing a mask is a photo mode of the Mask kind, through the same commands as a picker and Freehand rotation. So masks need no command of their own to be turned on, off or drawn with.
  - `PhotoModeRef::Mask { layer, shape }` names the layer and the part's shape.
  - `PhotoModeCommand::On` turns it on, the photo mode on before it going off. `Off`, Esc or another cursor end it. So does another photo opening or its layer removed, a layer being one photo's.
  - Each stroke or shape is a `PhotoModeCommand::Gesture`, with its points in the photo's coordinates as the viewport shows it. The session maps them back to the original image's and turns them into the layer's new part, as one step. `PhotoGesture` gains `Stroke`, `Shape` and `Points` with it.
  - The shapes on the photo are the photo mode's marks, sent with it as an Adjust photo mode's are, and drawn by the app with the one overlay.
  - What a mask shape declares, and whether the overlay showing the mask is the photo mode's view, are settled with masks' port (decision 74).
- **Geometry:** mask shapes are stored in original image coordinates and transformed through lens correction, perspective, orientation and crop by their forward point maps, a raster mask warped by the geometry's own kernel (decision 16).

### Retouch layers

Heal, clone and AI erase are layers, each holding many spots. They are listed between the adjustment layers and Image, past a thin divider. They are applied first whatever their place: retouch runs at camera RGB 20, before exposure and every colour and tone edit. They have opacity, hide, rename and delete as any layer, and move only among the retouch layers. Their spots are drawn from the Layers section's buttons or the Retouch cursors, Heal and Clone. This is one state, as a mask's are (decision 104). darktable's retouch module is ported as these layers in Phase 4, from darktable's master (decision 74), not in the first pass.

### Instances and order

Users get one instance of each tool, in a fixed pipeline order: no reordering, and no extra instances outside layers. The engine still creates operation instances internally, one per adjusted operation per layer.

- **Filled layers** (one Fill part) cover unmasked duplicates such as a second sharpening pass, two blended colour looks, or luminance and colour noise reduction blended by lightness and by chromaticity, with opacity as a bonus.
- **One instance of each tool per layer,** keeping one owning tool per parameter within each layer; the operation instances a tool adds are its own.

### Sequencing

A layer is not a contiguous block: each of its tool adjustments becomes instances at the fixed positions of the operations the tool drives, interleaved with the background and other layers.

1. Pipeline order first. A tool that drives several operations produces instances at several positions from one layer.
2. At the same position: background first, then layers bottom to top in the layers panel. This is the only place layer order matters.
3. Each instance blends with its input using the layer's mask times its opacity. One mask raster serves all of the layer's instances; geometry corrections come before any layer instance, so the raster stays aligned.
4. Only adjusted controls create instances: a layer where only Exposure's exposure slider was touched adds one instance.

Rule 4 holds for an operation the background runs too. Colour balance rgb's first step on a layer adds it there, bringing its gamut mapping inside the mask. Where the background also runs it, that mapping, which is not idempotent, moves colours the background's instance already pulled in, as a second instance does in darktable. How a layer treats that first step is settled with layers (decision 32), as a layer's white balance is (decision 27).

#### Example

The background has exposure, colour balance rgb and RGB curve; layer A (a face, brushed) has exposure +0.7 and colour balance rgb; layer B (the sky, an AI mask) has exposure −0.5 and RGB curve. RGB curve sits at darktable's 42, after colour balance rgb and before the tone mapper (decision 22). The pipeline runs:

```mermaid
flowchart LR
    rawstage["Raw processing,<br/>lens correction"] --> e0["Exposure<br/>background"] --> ea["Exposure<br/>layer A"] --> eb["Exposure<br/>layer B"] --> cc["Colour calibration"] --> b0["Colour balance rgb<br/>background"] --> b1["Colour balance rgb<br/>layer A"] --> c0["RGB curve<br/>background"] --> cb["RGB curve<br/>layer B"] --> tm["Tone mapper<br/>background only"] --> out["Output"]
```

Layer A's brighter face flows into everything downstream, the tone mapper included, so it is tone-mapped as genuinely brighter light rather than lightened on top. Both layers here use the background's tone mapper; a layer may choose its own, which replaces the background's within its mask, never stacked on it (decisions 33 and 34).

### Scene and display domains

The pipeline's core stays scene-referred, but editing is not purist. An operation goes before the tone mapper if it models light or needs values above display white. It goes after it if its job is how the final image looks. Every operation keeps darktable's place, so this is darktable's split (decision 22), except RGB curve and RGB levels, whose tools choose between two (decision 151). engine.md's [Order](engine.md#order) table has every operation.

- **Scene-referred, before the tone mapper:**
  - raw processing, white balance and colour calibration, exposure, the tone equalizer, colour balance rgb (contrast, colour grading);
  - RGB curve and RGB levels, as darktable's v5.0 order has them, while Curves and Levels work on Captured light, their default (decision 151);
  - denoise, sharpening, blur, lens corrections;
  - the tone mapper itself, whose parameters are global: layers change the light it receives, and a layer that chooses its own tone mapper replaces the background's within its mask, never stacked on it (decision 33, planned with layers).

  Every tool a layer can use acts at its darktable place, before the tone mapper, apart from darktable's display-referred effects.
- **Display-referred, after the tone mapper:** darktable's effects such as grain and vignette, and Curves and Levels where their Works on chooses Final tones (decision 151). These shape the look, on layers too, and the tone mapper still runs once.

**Caution:** everything after the tone mapper is tied to one display range, which makes rendering the same edit for SDR and HDR harder. Keeping physics before the tone mapper and only the look after it limits that risk.
