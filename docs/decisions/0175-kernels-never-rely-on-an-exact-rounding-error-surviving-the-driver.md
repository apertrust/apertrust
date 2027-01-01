# 0175. Kernels never rely on an exact rounding error surviving the driver

## Context

Some kernels compute a value's rounding error exactly, to carry it as a correction: Dekker's product, TwoSum and Fast2Sum, or `fma(a, b, -p)` with `p` the rounded product `a * b`. Each is exact in IEEE arithmetic only if every operation is rounded as written. The drivers do not promise that. WGSL lets them contract and reassociate, and they do: NVIDIA and RADV contract a written `a * b - c` into an fma, and RADV splits WGSL's `fma` into a product and a sum, shares the product with `p`'s and folds the difference to 0.

A probe kernel measured each way over 262,144 inputs, on the RTX 5060, the Radeon 780M on RADV (Mesa 26.2.4) and lavapipe. The share of inputs whose error came out exact:

| Error | RTX 5060 | Radeon 780M, RADV | lavapipe |
| --- | --- | --- | --- |
| `fma(a, b, -a * b)` | 100% | 0%, always 0 | 100% |
| The masked split (Dekker's product) | 100% | 100% | 100% |
| TwoSum | 0% | 0% | 0% |
| Fast2Sum | 0% | 100% | 100% |
| `(1 - w) - h` | 0% | 0% | 0% |

Lens correction's Newton step relied on `fma`'s exact error and left distortion unsolved on RADV (#2329). In Rotate and perspective on the RTX 5060, a rounded product subtracted outside its error term was contracted into an fma, which counted the error twice.

## Decision

**No kernel relies on an exact rounding error surviving the driver.**

- **An exact product error comes only from the masked split,** `product_error(a, b, p)`: each factor is split into 12-bit halves by a bit mask (`upper_half`, which rounds the high half by adding `0x800` and masking with `0xfffff000`), and the error is the halves' four exact products less `p`. It is never `fma(a, b, -p)` with `p` the rounded product.
- **Each half product, the value subtracted from them, and each partial sum of the split pass through a run-time zero,** `guarded(p, zero)`, which ORs `zero` into `p`'s bits. `zero` is a `uint` the kernel reads from a buffer or uniform that holds 0, so the compiler cannot tell the result is `p` and can neither fuse the product into the sum nor reassociate or fold it. The partial sums are guarded because Metal compiles every kernel with fast math (wgpu sets no math mode), which regroups a sum of guarded terms whose partial sums are not guarded. Lens correction reads the rim table's zero word in its lensfun maps and a uniform its setup writes as 0 in its refined hypot, and Rotate and perspective its uniforms' `zero`.
- **The rounded product is subtracted nowhere else, and enters any other sum only guarded,** since a driver may fuse its product into that sum and count the error twice.
- **A sum that nearly cancels, with smaller terms added after it, is guarded too,** as Lens correction's poly3 guards `q + (k₁ − k₀) · rd` before adding `rd³`'s error: fast math would add the small terms first and round them away.
- **A corrected sum with a larger value subtracted after it is guarded too,** as a Newton step `q + r / b` is guarded where the bounds' corner `d` is subtracted after it, as in Rotate and perspective's warp: fast math would subtract first, `(q − d) + r / b`, and round twice. On the M4, 74,016 of 1,949,717 corrected quotients were a unit off with the sum unguarded, and none guarded. Rotate and perspective's `divide` now steps the quotient on its bits (`nearest_quotient`) and adds nothing to it, so no kernel has such a sum now.
- **No kernel relies on an exact sum error:** TwoSum and Fast2Sum are not exact on every driver, and no kernel needs one.
- **A kernel that needs an exact error says so in a comment** and names the golden case or test that measures it, run on NVIDIA, RADV, lavapipe and Metal.
- The masked split's helpers are in `crates/color/slang/exact_product.slang`, shared by every kernel that takes an exact product or its error: `upper_half`, `guarded`, `product_error`, `product_less` (`a · b − c` correctly rounded where the product nearly cancels `c`), `quotient_remainder` (a division's remainder `a − q · b`, from `product_less`), `nearest_quotient` (a quotient stepped on its bits to the nearest by that remainder) and `square_residual` (a refined hypot's residual `a² + b² − h²`, the halves' products in a fixed order, not always exact). `crates/color/tests/exact_product.rs` measures them on the GPU.

## Options considered

- **Allowing fma-based errors:** RADV folds `fma(a, b, -a * b)` to 0, so the error is lost on every Radeon on Linux.
- **The masked split without the guard, or with only the half products guarded:** the drivers rearrange its sums. `crates/color/tests/exact_product.rs` measured, of 1,310,720 inputs, the product errors not exact:

  | Guard | Kernel | RTX 5060 | Radeon 780M, RADV | lavapipe | M4, Metal |
  | --- | --- | --- | --- | --- | --- |
  | None | `product_error` and `product_less` of the same factors | 0 | 1,309,577 | 0 | not run |
  | None | `product_error` alone | 0 | 0 | 0 | not run |
  | Half products only | `product_error` alone | 1,309,528 | 1,309,528 | 0 | not run |
  | Half products only | `product_error` and `product_less` of the same factors | 1,309,577 | 1,309,577 | 0 | not run |
  | Half products and the subtracted value | both | 0 | 0 | 0 | 1,090,811 and 1,090,804 |
  | Half products and the subtracted value | Lens correction's `rd · rd` and poly3 residual, of 1,048,576 | 0 | 0 | 0 | 1,021,183 and 1,038,074 |
  | Each partial sum too, and poly3's nearly cancelling sum | both, and Lens correction's shapes | not rerun | not rerun | not rerun | 0 |

  With only the half products guarded, NVIDIA and RADV fuse `guarded(a_hi · b_hi) − a · b` into an fma. Lens correction's poly3 residual adds the rounded `rd³` and its error: with `rd³` unguarded, 1,035,061 (RADV) and 1,034,865 (lavapipe) of 1,048,576 residuals counted the error twice, and none on the RTX 5060; guarded, none on any. On Metal, a harness compiling the same `product_less` in each math mode found no error with safe math and about 1,047,650 of 1,048,576 wrong with fast math, until every partial sum was guarded; guarding only the first one or two left most wrong. On a driver that does not regroup, the guard gives back its input, so the other GPUs' results are unchanged.
- **Allowing sum errors passed through a run-time uniform of 1,** which all three drivers kept: no kernel needs an exact sum error. Not now.
- **Float-float or fixed-point arithmetic everywhere an error matters:** costly in every kernel that would use it, and float-float sums are folded too.

## Consequences

- The rule is in [standards/gpu.md](../../standards/gpu.md#kernels), AGENTS.md's rule 25 and [engine.md](../engine.md#the-gpu). No check enforces it: review and the golden cases on NVIDIA, RADV, lavapipe and Metal do.
- The existing sites are fixed in pull requests of their own (#2372): lens correction's `exact_above` takes its error from `product_error`, its frame's `X · NormScale − CenterX` comes from `product_less`, its `hypot_refined` takes its residual from `square_residual`, and its poly3 residual adds `rd³` guarded after its nearly cancelling sum, guarded too; the stereographic projection's `cosc` is computed as `(2 - rh)(2 + rh)`; `trig`'s dead cosine compensation is removed.
- The agent kit's `slang-kernels` skill gets the same rule, in a pull request to the kit once this lands.
