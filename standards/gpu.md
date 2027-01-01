# The GPU and kernels

How the engine uses the GPU and how a kernel is written. The design is in [docs/engine.md](../docs/engine.md); the `slang-kernels` skill holds the kernel interface, its structure and Slang's derivative traps.

## A GPU-resident pipeline

- **Upload the raw once** and keep intermediates on the GPU, with no host round trip between operations.
- **Storage buffers by default;** the engine makes no textures. Geometry interpolates in its kernel with darktable's interpolators, never by hardware filtering, whose precision differs between GPUs (decision 16).
- **Every operation has a GPU path;** a CPU version is only a test reference. Without a hardware GPU the same kernels run on lavapipe (Linux) or WARP (Windows); there is no CPU code path (decision 7).
- **The engine submits only through `GpuContext::submit`,** never `queue.submit`, taking turns with a window reconfiguring its surface on the same device (decision 18).

## Kernels

Each operation's kernel lives in its own crate, `crates/op/<module>` (decision 20), written in Slang for its autodiff (decision 9) and compiled to WGSL that is committed. Shared colour maths is in `crates/color`; the pass header and `components.slang` (`add_at`, `set_at`; decision 10) in `crates/plugin`.

- **fp32 only:** redesign fp64 maths rather than translating it.
- **Never rely on NaN or infinity checks** (WGSL may assume they never occur); sanitize inputs at operation boundaries.
- **Never write a local vector component or array element at an index known only at run time:** FXC, the Direct3D 12 compiler the engine pins, fails on the vector component, and the array element, like a vector component in workgroup memory, is refused until tested on Windows. A vector component is written with `add_at` or `set_at` from `crates/plugin/slang/components.slang`; an array element at such an index is refused until it is tested on Windows. The engine's naga test checks every kernel (decision 10).
- **Write every element of workgroup memory before any invocation reads it:** the engine leaves wgpu's zeroing of it out, which made FXC take seconds over a reduction's shared arrays and WARP run it at every dispatch (decision 80). A reduction writes its own element before the first barrier; an atomic array is cleared with `store(0)`, then a barrier.
- **Never rely on an exact rounding error surviving the driver.** Take an exact product error only from the masked split, `product_error` in `crates/color/slang/exact_product.slang`, which splits each factor into 12-bit halves by a bit mask (`upper_half`) and is exact while the product stays above about 2⁻¹⁰³ (10⁻³¹), as image-scale values do (the same module's `product_less` and `square_residual` build sums from the same halves), never from `fma(a, b, -p)` with `p` the rounded product. The helpers pass each half product, the value subtracted from them and each partial sum through `guarded`, which ORs a run-time zero read from a buffer or uniform into its bits; subtract the rounded product nowhere else, and add it to any other sum only through `guarded`. Rely on no exact sum error. A kernel that needs an exact error says so in a comment and names the golden case or test that measures it, run on NVIDIA, RADV, lavapipe and Metal. RADV folds `fma(a, b, -p)` to 0, NVIDIA and RADV contract a written `a * b - c` into an fma, so a rounded product subtracted elsewhere counts its error twice, and Metal's fast math regroups a sum whose partial sums are not guarded, a nearly cancelling sum with smaller terms after it and a corrected sum with a larger value subtracted after it included (decision 175).
- **Keep kernels differentiable-friendly:** continuous parameters, no unnecessary hard clamps, thresholds or branches.
- **Derivative entry points:** every differentiable operation's kernel exports `<module>_backward` and `<module>_forward_diff`. The raw stage's kernels have none (decision 21), nor do those of operations with no continuous parameter a gradient flows through (decision 11). Use `pow0`, not `pow`.
- **Generated WGSL is committed** and validated with naga. It is never edited by hand: the hooks refuse an edit to it and point to its Slang source.

## Commands

```sh
tools/fetch-slang.sh             # pinned slangc into external/ (git-ignored), checksum-verified
tools/build-kernels.sh           # slang/*.slang -> generated/*.wgsl; commit the output
tools/build-kernels.sh --check   # lists stale or orphaned generated files; changes nothing
cargo run --release -p apertrust-golden -- run CASE --repeat 32   # speed comparison
WGPU_POWER_PREF=low cargo run --release -p apertrust-golden -- run CASE   # on an integrated GPU
```

A changed kernel also runs its golden and gradient checks, where it has them (the picker's and the scopes' kernels have neither) ([testing.md](testing.md#the-golden-image-harness)).
