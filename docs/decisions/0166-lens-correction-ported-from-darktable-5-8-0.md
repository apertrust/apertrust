# 0166. Lens correction ported from darktable 5.8.0

## Context

Lens correction is the first port taken from darktable 5.8.0 (tag `release-5.8.0`, commit f3d053079a) while the other ports stay on the reference release, 5.6.2, but for White Balance's and Colour Calibration's, ported from a commit of darktable's master that 5.8.0 holds and checked against 5.8.0 ([0027](0027-both-of-darktables-white-balances.md), [0003](0003-the-reference-is-darktables-latest-stable-release.md)). The whole project moves to 5.8.0 later. 5.8.0 changed what the port reads:

- a fifth embedded type, Panasonic's RW2 distortion;
- `hypotf` in place of `sqrtf(x² + y²)`, explicit `fmaf` in the spline and the positions, and the embedded method's fast-math section gone;
- the corrections done no longer reporting distortion for chromatic aberration alone;
- lensfun asked for single pixels on a coarse grid that is refined until it is accurate enough, with the pixels between interpolated;
- a warning when Lensfun's vignetting adds to the camera's own shading compensation;
- the Lensfun page usable when no camera or lens is recognised, and its menus moved to popovers;
- in the shared warp interpolator, `floorf` in place of truncation and its border path from −1, with `interpolation.c` built without fast-math;
- DNG opcode sizes validated, and a GainMap read from OpcodeList3.

The raw stage follows some of these changes ahead of the move too, and its check, `raw-run`, needs darktable's code to compare them with.

The questions are: how the harness renders lens cases, how a raw-stage change that follows 5.8.0 is checked, how the port's provenance names its release, what happens to the interpolator rotate and perspective shares on 5.6.2, how the kernel meets 5.8.0's arithmetic, and whether the Lensfun method copies the coarse grid.

## Decision

**The golden harness renders lens cases, and White Balance's and Colour Calibration's, with 5.8.0's darktable-cli,** and the raw stage where asked (`crates/golden/src/darktable.rs`):

- `NEXT_VERSION = "5.8.0"` beside `REFERENCE_VERSION`, and a second `Reference` variant, `Next`, beside `Release`;
- its darktable-cli is darktable's official 5.8.0 package ([0103](0103-golden-references-from-darktables-official-build.md)), named by `DARKTABLE_NEXT_CLI` alone. A fresh render checks its version against `NEXT_VERSION`, and `NEXT_VERSION` is hashed into each case's cache key, so a cached render is reused without the check;
- every `lens-*` and `lensfun-*` case has `reference: Reference::Next`, as rotate and perspective's `ashift-*` cases and Colour Calibration's `channelmixerrgb-*` cases do (below). Every other case keeps `Release`, and the whole-pipeline test keeps the release;
- `raw-run --reference next` compares the raw stage with 5.8.0, for a raw-stage change that follows 5.8.0 ahead of the project's move (decision 3's bridge). `temperature` is written at version 5, as for White Balance, whose raw-stage checks use it, and highlight reconstruction is off on both sides, its version 5 and inpaint opposed fixes not ported ([0027](0027-both-of-darktables-white-balances.md)). `raw-run` compares with the release unless asked;
- a machine with 5.8.0 at the package's default location names 5.6.2's darktable-cli with `DARKTABLE_CLI`.

This is a bridge until the whole project moves. At that move, `REFERENCE_VERSION` becomes 5.8.0, the lens, ashift and `channelmixerrgb` cases become `Release`, and `Next`, with `raw-run`'s `next`, `NEXT_VERSION` and `DARKTABLE_NEXT_CLI` are removed.

**Provenance:** `apertrust-op-lens`'s manifest says `release: "5.8.0"`, `commit: "f3d053079a"`, and its specs' headers name the tag and the commit. `temperature`'s and `channelmixerrgb`'s manifests say the same, as their processing was ported from a commit 5.8.0 holds ([0027](0027-both-of-darktables-white-balances.md)). Ported files keep darktable's copyright line.

**The shared warp interpolator follows 5.8.0** (`apertrust_color::interpolation`, [0123](0123-the-warp-interpolator-a-setting.md)), one module for every warp:

- 5.8.0's change only affects a position between −1 and 0. There 5.6.2 truncates and reads one pixel to the right of its taps, and 5.8.0 takes `floorf`, lets its mirrored path start at −1, and reads the taps' own pixels.
- Lens correction clamps every position to `[0, width − 1]` and `[0, height − 1]` of its bounds before sampling, in both methods. So truncation and `floorf` agree, and the −1 path is never reached. Its samples are 5.8.0's with 5.6.2's code.
- Rotate and perspective samples outside the image, so it takes `floorf` and the −1 bound with the interpolator. The maintainer names 5.8.0 for it too (decision 3's bridge): its cases render with 5.8.0's darktable-cli (`Reference::Next`), and its manifest names 5.8.0. 5.8.0's homography order (`499769e72f`) is not followed; `docs/ports/ashift.md` gives the numbers.
- `dt_interpolation_compute_sample`, one channel at a stride, is `Pixel4c`'s taps and indices summed for one channel in darktable's order. The lens kernel does that in its own Slang (`crates/op/lens/slang/lens.slang`), shared by both methods' entry points. It moves to `apertrust-color` when a second crate needs it (rule 14).

**5.8.0's arithmetic in the port:**

- **On the CPU** (setup, maps, region): `f32::hypot`, the platform's `hypotf`, which is what `hypotf_refined` returns; `f32::mul_add` wherever darktable writes `fmaf` (`_interpolate_linear_spline`, `_calc_vignette_spline`, `_process_md`'s and `_distort_mask_md`'s positions); plain f32 elsewhere, in darktable's order.
- **In the kernel:** the refined hypot that darktable's `hypotf_refined` gives in a comment, which darktable tested to be bit-identical to `hypotf`, in the lens kernel's Slang. `fma` goes where darktable writes `fmaf`. Direct3D 12's `mad` may not fuse, so positions there can differ in the last bit; the cases measure it on Windows.
- lens.cc is still compiled with darktable's release `-ffast-math` (the GCC pragmas it removed were never honoured by clang on macOS). `interpolation.c` is now built with `-fno-fast-math -ffp-contract=off`, so the interpolator's sums are unfused, in the order the Rust restatement already keeps.

**The Lensfun method evaluates lensfun's maps per pixel on the GPU,** not on darktable's grid (0165):

- darktable 5.8.0 asks lensfun for every 8th pixel on both axes and interpolates bilinearly between them. It halves the step while the interpolated cell centres miss lensfun's own values by more than 0.01 px (vignetting: 10⁻⁴), and accepts up to 0.05 px where the error is lensfun's own noise.
- The port computes each pixel's maps exactly, as the grid approximates them. Its difference from darktable is the grid's own error, bounded by those tolerances, far below a ΔE2000 tolerance. The cases measure it.
- Each pixel is asked for alone, so 5.6.2's drift along a row (up to 0.25 px) is gone, and the column table with it.
- Vignetting is a factor lensfun gives for a pixel of 0.5, which multiplies the pixel. A negative input therefore stays negative, where 5.6.2's lensfun clamped it to 0.

**New image data, read in `apertrust-raw` over rawler** ([0025](0025-lens-correction.md)):

- **Panasonic's distortion:** `LensCorrection::Panasonic { a, b, c, scale }` from IFD0's tag 0x0119 (`GenericTiffReader`), sixteen little-endian `i16`, valid when the low nibble of entry 7 is 1, as darktable's `_check_lens_correction_data` decodes it; else, in a TIFF darktable exported, IFD0's 0xf119 (built).
- **The camera's shading compensation:** `Camera::shading_compensation`, from Panasonic's maker note 0x008a or Olympus's CameraSettings 0x050c. It is read, and used only by Lensfun's warning (planned).
- **A DNG's OpcodeList3 GainMap** is applied by demosaic and rawprepare in 5.8.0, not by lens. So it is outside this port. It joins those ports at the move.

## Options considered

- **The whole project on 5.8.0 now:** every case rendered again, and every port's upstream diff reviewed, which is the move's own work.
- **Lens correction on 5.6.2:** the port would be written to code 5.8.0 has replaced (the grid, the spline's `fmaf`, the corrections done, Panasonic, the page's states), then rewritten at the move.
- **`raw-run` on the release alone:** a raw-stage change that follows 5.8.0 would be compared with code 5.8.0 has replaced.
- **A separate darktable-cli found by version on `PATH` or at the install location:** two installs share those, and a wrong one would render silently. A variable of its own fails loudly.
- **The interpolator kept on 5.6.2 until the move:** rotate and perspective's edge pixels, from −1 to 0, would stay one pixel off, and its cases could not be checked against 5.8.0 before the move.
- **A variant of the interpolator per caller:** two behaviours to keep where lens correction needs neither.
- **darktable's grid copied, on the CPU in `prepare`:** a million points of lensfun's maps per plan at 60 MP, on the CPU, for each viewport region and tile, the per-pixel work rule 23 keeps on the GPU.
- **darktable's grid copied, on the GPU:** choosing the step needs the error read back to the CPU, a host round trip in every plan (rule 22).

## Consequences

- `docs/ports/lens.md` and `docs/ports/lens-lensfun.md` cite 5.8.0, the tag, the commit, its functions and lines. Their slices add Panasonic, the shading flag and the warning, and mark what the built Fujifilm setup changes.
- `crates/golden/src/darktable.rs` gains `NEXT_VERSION`, `Reference::Next` and `DARKTABLE_NEXT_CLI` with the first lens golden case (Slices, 5). `docs/testing.md` and `standards/testing.md` say how to install it.
- `standards/darktable.md` names Lens correction's release beside the reference release.
- The move of the whole project to 5.8.0 is planned. It takes the interpolator's `floorf` and its −1 bound, White Balance's and Colour Calibration's cases and the equivalences of their processing from the bridge to the release ([0027](0027-both-of-darktables-white-balances.md)), the OpcodeList3 GainMap for demosaic and rawprepare, and removes the bridge.
