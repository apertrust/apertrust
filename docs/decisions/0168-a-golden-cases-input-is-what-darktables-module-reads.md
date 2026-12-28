# 0168. A golden case's input is what darktable's module reads

## Context

A golden case runs the port on darktable's render with the module off and compares it with darktable's render with the module on ([0061](0061-golden-image-tests-against-darktable-cli.md)). That assumes the module reads what the off render shows. darktable's pipe computes only the region each module asks of the one before it (`modify_roi_in`), and demosaic interpolates its output region without the neighbours outside it ([0128](0128-crop-compared-against-darktables-render-without-it.md)). A module whose geometry reads less than the whole image therefore reads, near that region's edges, other values than the off render's.

Lens correction's Fujifilm cases show it (Apple M4, darktable 5.8.0's official arm64 build, [docs/ports/lens.md](../ports/lens.md#golden-results)):

- **The regions:** `lens-fuji` and `lens-fuji-v7` read 6043 × 4163 at (103, 2) of a 6250 × 4168 image, and `lens-fuji-finetune` 5695 × 3973 at (277, 97).
- **The edges:** X-Trans Markesteijn renders a region's outer 12 pixels otherwise than the whole image's demosaic, by up to 0.03 in red and blue and about a seventh of that in green.
- **On the off render:** the three cases fail at maxima of 17.56, 17.99 and 14.82 ΔE2000, with 42,102, 42,174 and 53,257 pixels over 0.05, every one within about 11 pixels of the image's edges.
- **On darktable's input to the module:** the same cases reach maxima of 0.0115, 0.0111 and 0.0145, every mean below 0.0001. The largest value difference is 2.2e-5, the last bits of the GPU's and darktable's fast maths.
- **Rotate and perspective's cropped case,** `ashift-crop`, reads 3877 × 2536 at (0, 66) of 3908 × 2602. It passed at darktable's tolerance at a max of 2.0257, and reaches 0.0055 on darktable's input.

## Decision

**A golden case's input is what darktable's module reads.** Where the operation's geometry reads only a region of its input, the input is darktable's render with the module off, with that region replaced by darktable's render of the region alone. Elsewhere the input is the off render, unchanged.

- **The region** is the operation's `Geometry::input_region` of its whole output, at full resolution from an input of the off render's size: the bounds an untiled plan reads ([0025](0025-lens-correction.md), [0016](0016-geometry-for-operations-that-move-pixels.md)). The params are the case's, resolved over the operation's defaults for the image as the planner resolves them, and the image context is the case's plan's. An operation without a geometry, or one that reads its whole input, keeps the off render.
- **darktable renders the region alone** from the off sidecar with a crop of it appended: crop params version 3, a free ratio, unmasked. darktable's pipe then asks each stage before the crop for that region, as the module would. The crop's fractions are chosen so that darktable's f32 arithmetic (`modify_roi_out`, `modify_roi_in`) gives the region's corner and size exactly. A region that reaches the image's far side from inside needs an exact product, which depends on the image's size: at the cases' sizes, 2592, 2602, 3908, 4168 and 6250 pixels, 16% to 20% of the starts have none, and at 4097 pixels 63%. The harness refuses such a case with an error and never renders a near region.
- **No module between the case's module and the crop may change the region the crop asks for** (`modify_roi_in`), as none of the cases' does: a geometry there, or a neighbourhood that widens the region, would have the stages before it compute another region. A sidecar with a custom module order (`iop_order_version` 0) could put the crop anywhere, so the harness refuses it.
- **Cached as a render of its own:** under the case's key, in a folder keyed by the region's sidecar, so every other case keeps its references and its key.
- **Crop keeps the off render:** its expected output is cut from its own input ([0128](0128-crop-compared-against-darktables-render-without-it.md)), so its comparison never reads what darktable's crop reads.
- **The comparison isolates the module.** It is not a departure in the sense of [0063](0063-departures-from-darktable-and-views-below-full-scale.md). Apertrust's pipeline still renders a region from the whole photo's demosaic, as its tiles and views do ([0128](0128-crop-compared-against-darktables-render-without-it.md)). The whole-pipeline exit test, which compares Apertrust's render with darktable's, is unchanged ([0062](0062-the-whole-pipeline-comparison.md)).

The code is `crates/golden/src/module_input.rs`, called by `render::render_case`.

## Options considered

- **Masking the edge band:** comparing all but the region's outer pixels hides the place a wrong bound or mirror shows first, and the band's width would be X-Trans's, not every demosaic's.
- **A wider tolerance:** a max of 18 ΔE2000, or 53,000 pixels allowed over it, would hide any warp error ([0127](0127-a-golden-case-may-allow-a-few-pixels-over-its-max.md)).
- **A whole-image input, with the difference recorded as deliberate:** the port would then be held only by its interior. A real error at the bounds, the part of the warp that differs most between darktable's and a naive port, would pass as the recorded difference.

## Consequences

- `render_case` returns the region input for `run`, `render` and the gradient check on a case. `lens-fuji`, `lens-fuji-v7` and `lens-fuji-finetune` pass at `LENS`, and `ashift-crop`'s max falls from 2.0257 to 0.0055. Every other case's input, key and numbers are unchanged.
- [testing.md](../testing.md) describes the region input, [docs/ports/lens.md](../ports/lens.md) gives the numbers, and decision 128's last consequence points here.
- A port whose geometry reads a region gets darktable's input to its module without a change to the harness. A Bayer demosaic's region edges are measured where a case has one.
