# darktable

darktable is the migration's reference, never a dependency (decision 2). This standard says how a module is ported, which source it is ported from, and how image quality is judged. The `port-module` skill walks through a port; [docs/testing.md](../docs/testing.md) holds the harness's design.

## A reference, never a dependency

- **Never load or link darktable modules.**
- **The migration ends once,** for the whole project, when every first-pass darktable module is in the app, as its operation and its tool, and passes its comparisons (end of Phase 3); a tool over an operation of Apertrust's own counts neither way (decision 131).
- **After it,** Apertrust evolves on its own and claims no dependency on darktable; ported files keep darktable's copyright and provenance ([licences.md](licences.md#the-licence-header)).

## The reference release

- **The reference is darktable's latest stable release, currently 5.6.2** (decision 3): port from the source at its tag, `release-` and the number, not a newer checkout.
- **The number lives in `REFERENCE_VERSION`** (`crates/golden/src/darktable.rs`, read by the harness, `tools/compare-cpu.sh` and the `port-module` skill's `$DT_TAG`) and in each operation manifest's provenance. Prose, commands and comments say "the reference release".
- **A port the maintainer names may take a newer release** ahead of the project's move to it (decision 3): Lens correction is ported from 5.8.0 (decision 166), Rotate and perspective follows its warp interpolator, and White Balance's and Colour Calibration's processing is checked against it, their cases rendered by 5.8.0's darktable-cli, named by `DARKTABLE_NEXT_CLI`. The whole project's move to 5.8.0 is planned.
- **Two exceptions are ported from darktable's master** at a commit their port specs name:
  - White Balance's and Colour Calibration's processing, at `19b8bd7bcd`, which 5.8.0 holds (decision 27); their cases are rendered by 5.8.0's package, as above;
  - masks and retouch, in Phase 4 after the migration (decision 74), their cases to be rendered by darktable's official nightly build of their commit, which the harness gains with the port (planned).
- **To move to a new stable release:** re-render the golden references with its darktable-cli, review each ported module's upstream changes and follow them (`port-module`, "Following an upstream darktable change"), then update the constant and each port's provenance.

## A port's steps

Each darktable module is ported the same way:

1. **A short spec** in `docs/ports/<module>.md` from darktable's source, noting deliberate differences and listing the module's actions and default shortcuts with their Apertrust ids (decision 98).
2. **The kernel in Slang** with its derivative entry points: none in the raw stage, nor for an operation with no continuous parameter a gradient flows through ([gpu.md](gpu.md#kernels)).
3. **The golden-image test** (for the raw stage, `raw-run` and `raw-defaults`) and **the gradient check**, or the understood gap recorded in the spec ([testing.md](testing.md#the-golden-image-harness)).
4. **Provenance** (darktable module and source revision) in the manifest.

## Correctness

- **Image quality is judged by golden-image ΔE2000 tests** with per-case tolerances, never by eye:
  - during the migration, against darktable-cli at the reference release;
  - after it, against Apertrust's own renders taken at the commit that completes the migration, each change to a baseline a deliberate, reviewed decision for the log (decision 2).
- **The one exception:** darktable-cli stays the reference for the decoders of images other than raws, their decoded samples before any processing, never the processing (decision 111).
- **An operation of Apertrust's own** is tested without darktable at every stage: against its own CPU reference, by its tool's invariants table, by the gradient check and, once it ships, by Apertrust's baselines (decision 131; [docs/testing.md](../docs/testing.md)).
