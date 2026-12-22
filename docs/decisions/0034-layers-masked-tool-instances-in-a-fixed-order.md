# 0034. Layers: masked tool instances in a fixed order

## Context

Local edits need masks. darktable gives each module instance its own mask and lets users add instances and reorder them; layered image editors composite finished images on top of each other. How does Apertrust mask edits without leaving the scene-referred pipeline, and without darktable's free reordering ([0001](0001-what-apertrust-is-the-principles.md))?

Layers come in Phase 4, after the migration ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), so their maths may depart from darktable's where that serves photographers. The masks are ported from darktable's master ([0074](0074-masks-ported-from-darktables-master.md)).

## Decision

**Layers are masked tool instances at their pipeline positions,** not compositing on top of the finished image, which would be display-referred. Planned for Phase 4.

**A layer** is a first-class object in the edit and the session protocol: a name, a mask, an opacity, a blend mode, an enabled flag and its tool adjustments. The engine expands it into operation instances; users, the interface and MCP see layers, never instances. The pipeline becomes a graph with layers. **Image** is the whole photo's edit, the layer under all others.

**Fixed order, one instance per tool:**

- Users get one instance of each tool, in the fixed pipeline order ([0022](0022-pipeline-order-and-the-default-pipeline.md)): no reordering, and no extra instances outside layers.
- Extra instances come only through layers, filled layers included, which cover unmasked duplicates such as a second sharpening or two blended looks.
- One instance of each tool per layer, keeping one owning tool per parameter within each layer.

**Sequencing:** a layer is not a contiguous block. Each of its tool adjustments becomes instances at the fixed positions of the operations the tool drives. At one position Image runs first, then layers bottom to top as the layers panel shows them, the only place layer order matters. Only adjusted controls create instances.

**How much of a layer applies:** each instance applies by the layer's mask times its opacity, **in each slider's own unit**. At 50%, Exposure and the tone equalizer give half the stops (−2 EV gives −1 EV), a curve goes halfway to straight, and every other change is mixed halfway in linear light, as darktable mixes. Each layer-capable operation declares which of the three it uses. A slider on a layer starts at zero and moves the photo from what Image and the layers under it give.

**Blend modes:** darktable's for scene-referred work, in its order and sections: normal, average, difference, multiply, divide, addition, subtract, geometric mean and harmonic mean; the red, green and blue channels; lightness and chromaticity, with darktable's fulcrum where it uses one. Lightness and chromaticity carry darktable's two-instance recipe for luminance and colour noise as two filled layers.

**A mask is a list of parts,** Flexi's tree underneath ([0074](0074-masks-ported-from-darktables-master.md)):

- **Parts:**
  - brush with optional edge-aware auto-masking;
  - linear and radial gradients;
  - paths;
  - luminance and colour ranges;
  - depth (by distance from the camera, from a depth model);
  - AI selections (subject, sky, background, people, a clicked object);
  - **Fill** (the whole photo);
  - another layer's mask.
- **Combined top to bottom,** each part changing the mask the parts above it made, starting from an empty mask: Add as the maximum, Intersect as the minimum, Subtract as the mask times one minus the part. These three are the only operations. Whether Add and Intersect keep the maximum and minimum or take darktable's screen and product, which blend more softly where feathered parts overlap, the masks-on-the-GPU spike settles, behind the same names. Parts can be dragged to reorder. Each part can be inverted.
- **A mask with no parts changes nothing.** New Filled Layer and Fill Mask give a layer a Fill part, which other parts can be subtracted from. Deleting a part only ever shrinks where a layer acts.
- **Feather and Edge** refine the layer's whole mask after its parts: a blur and a guided filter.
- **Range parts are read once per layer** on the photo with Image's edits and no layer's, at a reference point, scene-linear after colour calibration. The result serves every instance in the layer, so the mask looks the same whatever tools the layer holds and no layer's mask depends on another layer's edits. Per-tool evaluation stays as an advanced option.
- **Shapes** are stored in the original image's coordinates and mapped forward through the geometry ([0016](0016-geometry-for-operations-that-move-pixels.md)).
- **Drawn** from the Layers section's buttons or from the Mask cursors on the Toolbar's well, Brush, Linear gradient, Radial gradient, AI object and Path ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)). It is one state: a part's button pressed chooses its cursor, which the well shows, and the cursor chosen shows the button on. Each stroke or shape is one step on the chosen layer's mask.

**AI parts** store their request (the model, the class or the clicked point) and the resulting raster in `.apdata`:

- copied, synced or applied by a style, they are recomputed once per photo, all its AI parts together, with a quiet progress status;
- an edit on this computer that changes what is under one, such as an AI erase in its area, recomputes it within that edit and its undo step, the old raster in use until the new one is ready;
- never by itself on opening, after an update or on another computer: a raster that no longer matches is marked, with Update;
- a brush that fixes an AI part is a part of its own, so a recompute replaces only the AI part.

**The list,** top to bottom: the adjustment layers, then the retouch layers, then Image, a thin divider between the two kinds of layer and no headings; a new layer goes at the top of its kind.

**Retouch layers,** heal, clone and AI erase, each holding many spots, apply first whatever their place in the list, since retouch runs before the adjustments; their type icon's tooltip says so. They have opacity, hide, rename and delete as any layer, and move only among the retouch layers. Their spots are drawn from the Layers section's buttons or the Retouch cursors, Heal and Clone, one state as a mask's are. darktable's retouch module is ported as these layers in Phase 4, not in the first pass.

**Global tools stay on Image:** the raw stage, lens correction, geometry and the others a tool's page marks background only, shown unavailable on a layer with the reason. A tone mapper on a layer replaces Image's within the layer's mask, never stacked on it ([0033](0033-one-tone-mapper-per-edit.md)).

**Colour Calibration's adaptation on a layer** is allowed only with a mask, stacked: it runs after Image's inside the mask and corrects what remains, starting at no change, its picker reading the pixels as Image left them. That is darktable's second, masked colour calibration for mixed light.

**Limits:** a notice past the count where editing slows, and a hard limit only where the engine can no longer render within its memory budget, both set by the stress test. Brush strokes and AI parts count as well as layers.

**Styles preview on hover,** and apply as layers with opacity (planned).

## Options considered

- Compositing at the end of the pipe: display-referred, so a brightened face would not be tone-mapped as brighter light.
- darktable's free reordering and multiple instances: flexibility the principles leave out.
- Range masks evaluated per instance: a layer's mask would change with its tools.
- darktable's linear mix for every slider: −2 EV at 50% gives −0.68 EV and +2 EV gives +1.32 EV, so burns and dodges feather unevenly. It could be compared with darktable, which the slider's own unit gives up for exposure and curves.
- Parts combined whatever their order (every Add, then every Intersect and Subtract): a brush could not paint back what a range cut out without a visible group.
- An empty mask covering the whole photo, as darktable's empty Flexi mask does: a slip, or deleting the last part, would turn a local edit global.
- A layer's colour calibration replacing Image's adaptation inside the mask: cleaner colour, but confusing after Image has been adapted.
- Retouch as a tool with a spot list, as darktable's, or retouch layers mixed with the adjustment layers: a second way of marking areas, or a list whose order misleads, since retouch runs first wherever it sits.
- Retouch layers in a band under Image, headed: their place would follow the pipeline, but the headings take room in a pinned section, and commercial raw editors list retouch above the image.
- Normal, lightness and colour alone as blend modes: fewer to learn, but darktable's users know its set.
- More mask operations, as Flexi's seven: rarely needed by photographers, and hard to predict where soft edges overlap.
- Fixed hard limits on layers and parts: simpler, but the right numbers depend on the machine, and the principles rule out removing capability to simplify.
- AI parts recomputed mask by mask, or automatically everywhere: repeated prompts, or results that drift between GPUs and model versions.
- darktable's styles as they are: tied to instances and order.

## Consequences

- A layer's first step on an operation the background also runs adds a second instance inside the mask; for colour balance rgb, whose gamut mapping is not idempotent, how a layer treats that step is settled with layers.
- A layer's `base` for bindings, and how a tool's defaults and unavailable controls follow from running on Image or on a layer (darktable's per-instance defaults, such as exposure's), are designed with layers.
- darktable's two "sharpen demosaicing" presets of diffuse or sharpen are left out: they need an instance moved before input colour, and Demosaic's capture sharpening does that job there.
- Golden comparisons with darktable cover opacity for the operations that mix linearly, drawn shapes and the refinement; range parts and layer order are checked by Apertrust's own invariants.
- The Mask and Retouch cursors ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)) come with layers: their group settings, amounts, keys and what a press does with no layer to draw on are designed with them.
- Spikes before Phase 4's interface:
  - the layer graph (15 layers, 100 brush strokes and 5 AI parts at 60 MP on the M4, the RTX 5060 and lavapipe);
  - masks on the GPU (brushes and paths);
  - shapes through the geometry;
  - AI parts through ONNX Runtime ([0060](0060-ai-inference-with-onnx-runtime.md)).
