# 0167. Lens correction renders in two passes, its derivatives in one

## Context

Lens correction's embedded method was specified as one pass ([0025](0025-lens-correction.md)). Each of the warp's taps would compute its own pixel's gains: the manual vignette's and the vignetting's divisor. That way the four fine-tunes' derivatives are exact and nothing is held. The spec asked for a timing, and a decision of its own if one pass were slower than two.

The kernel written to that spec measures, release build, Apple M4, median of the pass:

| Pass | 26 MP | 60 MP |
| --- | --- | --- |
| One pass: the gains at every tap, then the per-channel bicubic warp | 137 ms | 320 ms |
| The warp alone, gains off | 36 ms | 85 ms |
| A per-pixel copy pass | 12.7 ms | 29 ms |
| Two passes, estimated: a gain pass, then the warp | 51 ms | 119 ms |

One pass costs about 2.7 times as much as two would. Two cheaper variants of one pass were measured slower still: green's gains shared with red and blue, and an unrolled spline search. Each output pixel reads 16 taps for each of 3 channels, so one pass computes 48 spline lookups and radii a pixel, where darktable computes one per input pixel. darktable 5.8.0's `_process_md` is two loops: the vignetting divides a copy of the input, then the warp samples that copy (0166).

## Decision

**Two passes for the render,** in `crates/op/lens/slang/lens.slang`:

1. **`vignette`, per pixel over the input region:** `rgb · (1 + g)` with the manual vignette's gain `g` where its strength is above 0 (planned, task 10), then all four channels divided by `max(1e-4, sf)` with the vignetting flag on. It writes image-shaped scratch of the input region, 16 bytes a pixel, in darktable's order and rounding, so each stored value is the value darktable's buffer holds.
2. **`main`, the warp:** each channel sampled from the scratch at its own position, positions with 5.8.0's `fma`.

Where neither gain applies (vignetting off and the manual vignette at 0), `prepare` gives `main` alone, reading the input, with no scratch. The scratch is counted in the plan's memory as any buffer: about 61 MB for a 2400 × 1600 viewport, and a tile's input region in a tiled export, 16 bytes a pixel.

**The derivative entry points keep the one-pass form.** `lens_forward_diff` and `lens_backward` belong to the warp pass and read the operation's input. They recompute each tap's gains and their tangents, so the four fine-tunes' derivatives stay exact, with no tangent image held. The warp pass binds the input and the scratch: `main` reads the scratch, the derivative entry points the input. A GPU test holds `main`'s output equal, bit for bit, to the derivative entry points' primal, which checks that the two forms are one function. The gradient check compares the entry points with finite differences of whole two-pass renders, which a slot needs ([0011](0011-a-differentiable-pipeline-and-matching-a-reference-photo.md)).

The Lensfun method, planned, renders the same way in correct mode: the manual vignette and lensfun's vignetting in `vignette`, the maps in `main`. In distort mode the manual vignette alone is in `vignette`, and lensfun's vignetting multiplies `main`'s output (0165).

## Options considered

- **One pass, as specified:** exact derivatives with nothing held, at 137 ms at 26 MP and 320 ms at 60 MP, too slow for a drag of the vignetting fine-tune or for an export.
- **Two passes with derivatives through the scratch:** the vignetting fine-tune's tangent would need a second image of 16 bytes a pixel, written by the first pass and read by the warp.
- **A gain image of one f32 a pixel, `(1 + g) / max(1e-4, sf)`, multiplied at each tap:** 4 bytes a pixel, but one product where darktable rounds twice, so values off darktable's by up to an ulp, and still 16 reads of it a channel.

## Consequences

- `docs/ports/lens.md`'s Per pixel, Gradients and task 4 describe the two passes, and the porter's kernel (task 4) splits `main` into `vignette` and `main`, keeping its derivative entry points.
- `docs/ports/lens-lensfun.md` follows the same structure.
- [0025](0025-lens-correction.md)'s "one pass" is replaced by this decision's two passes and one-pass derivatives.
