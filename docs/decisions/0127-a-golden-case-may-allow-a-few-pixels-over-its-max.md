# 0127. A golden case may allow a few pixels over its max

## Context

A golden case passes within its tolerance, a mean and a max ΔE2000 ([0061](0061-golden-image-tests-against-darktable-cli.md)), `Tolerance::DARKTABLE` by default: a mean of 2.3 / 3 and no pixel over 2.3. A warp's output has pixels where the last bit of a position decides whether it falls inside the photo, where the pixel shows the photo, or a hair outside its edge, where it is 0. That bit follows both darktable's build and the GPU:

- **darktable's builds:** its release build contracts products and sums into fused multiply-adds, and its macOS arm64 and x86-64 builds contract and call `sinf`, `cosf`, `expf` and `atanf` differently. Rotate and Perspective's kernel follows the macOS arm64 build's order ([docs/ports/ashift.md](../ports/ashift.md#precision-and-special-values)).
- **The GPU's fusing of `fma`:** Metal keeps it fused; HLSL's `mad` and SPIR-V's `Fma` may be split into a multiply and an add, and two GPUs need not split it alike.

Measured with `apertrust-golden run` on rotate and perspective's nine cases, 9 MP to 29 MP ([docs/ports/ashift.md](../ports/ashift.md#golden-results)):

- **Apple M4, darktable 5.6.2's macOS arm64 build:** all nine pass with no pixel over 2.3.
- **Radeon 780M (RADV, Vulkan), darktable 5.6.2's Linux x86-64 AppImage:** every mean at most 0.0003; `ashift`, `-bilinear`, `-lanczos2`, `-lanczos3` and `-v5` have 2 pixels over (max about 47.6, at (0, 0) and (4060, 829)), `ashift-specific` 1 (max 8.54), `ashift-rotate` 3 (max 48.3), `ashift-xtrans` 2 (max 34.3); `ashift-crop` none (max 2.03).
- **RTX 5060 (Vulkan), the same AppImage:** other pixels over than the 780M's, `ashift`'s at (404, 2465) where the 780M's is at (4060, 829), `ashift-rotate`'s at other positions, and `ashift-xtrans` with 3.

Every one of them lies on the photo's edge. No single order of arithmetic gives darktable's bit there for every build on every GPU.

## Decision

**A case's tolerance holds a count of pixels allowed over its max,** `Tolerance::over_max`, 0 by default and in `Tolerance::DARKTABLE`. A case passes when its mean is within the tolerance's mean and at most `over_max` pixels are over its max. `apertrust-golden run` prints the allowance beside the pixels over the max where it is not 0, "(≤ 3)".

- **Only for the photo's edge:** an allowance is given only for pixels where the last bit of a position decides whether a pixel lies inside or outside the photo. It is for geometry only, never to cover an algorithm that differs from darktable's.
- **The other thresholds still apply:** the mean is held as before, the max still decides which pixels count, and a case whose differences spread past its few pixels fails.
- **Each allowance has its reason** in its case's doc comment and in its port spec's results, with what was measured on which hardware.
- **Rotate and Perspective's nine cases** allow 3 (`ASHIFT` in `crates/golden/src/cases.rs`), `ashift-crop`'s included, the most measured on any GPU; the kernel keeps the macOS arm64 build's order.

## Options considered

- **Following darktable's x86-64 order:** it would move the edge pixels the M4 now matches to the other side there, and the GPUs would still differ among themselves.
- **The source's plain order of arithmetic:** with the homography in plain f32 sums the M4 already lands each edge pixel on the other side (3.41 to 21.76). No build compiles the source's order, so it would likely fail on every build.
- **A share of the image, as the whole-pipeline test's 0.01% of pixels over 2.3** ([0062](0062-the-whole-pipeline-comparison.md)): about 1,000 pixels on a 10 MP case, loose enough to hide a wrong row or column.
- **A wider max for the cases:** the edge pixels are 8 to 48 ΔE2000 over, so the max would allow nearly any error.

## Consequences

- `Tolerance` in `crates/golden/src/delta_e.rs` has the field and `Stats::passes` checks it; every case but rotate and perspective's allows 0.
- [testing.md](../testing.md#the-golden-image-harness-during-the-migration) describes the allowance with the tolerances.
- docs/ports/ashift.md gives the measurements on each GPU and the allowance.
- The `golden-tests` skill, in the agent kit, describes a case's tolerance as its mean and max; it says the same once this lands.
