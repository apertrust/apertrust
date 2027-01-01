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
- **The rounded product is subtracted nowhere else,** since a driver may contract that subtraction into an fma and count the error twice.
- **No kernel relies on an exact sum error:** TwoSum and Fast2Sum are not exact on every driver, and no kernel needs one.
- **A kernel that needs an exact error says so in a comment** and names the golden case or test that measures it, run on NVIDIA, RADV and lavapipe.
- The masked split's helpers are in `crates/color/slang/exact_product.slang`, shared by every kernel that takes an exact product or its error: `upper_half`, `product_error`, `product_less` (`a · b − c` correctly rounded where the product nearly cancels `c`) and `square_residual` (a refined hypot's residual `a² + b² − h²`, the halves' products in a fixed order, not always exact). `crates/color/tests/exact_product.rs` measures them on the GPU.

## Options considered

- **Allowing fma-based errors:** RADV folds `fma(a, b, -a * b)` to 0, so the error is lost on every Radeon on Linux.
- **Allowing sum errors passed through a run-time uniform of 1,** which all three drivers kept: no kernel needs an exact sum error, and it relies on compilers not seeing through the uniform. Not now.
- **Float-float or fixed-point arithmetic everywhere an error matters:** costly in every kernel that would use it, and float-float sums are folded too.

## Consequences

- The rule is in [standards/gpu.md](../../standards/gpu.md#kernels), AGENTS.md's rule 25 and [engine.md](../engine.md#the-gpu). No check enforces it: review and the golden cases on NVIDIA, RADV and lavapipe do.
- The existing sites are fixed in pull requests of their own (#2372): lens correction's `exact_above` takes its error from `product_error`, its frame's `X · NormScale − CenterX` comes from `product_less`, and its `hypot_refined` takes its residual from `square_residual`; the stereographic projection's `cosc` is computed as `(2 - rh)(2 + rh)`; `trig`'s dead cosine compensation is removed.
- The agent kit's `slang-kernels` skill gets the same rule, in a pull request to the kit once this lands.
