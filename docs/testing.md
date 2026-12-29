# Testing

## In short

Testing is how Apertrust knows its images are right: image quality judged by measurement, never by eye. The golden-image harness came before any engine code, because image quality, not feature count, is the hard part ([decision 61](decisions/0061-golden-image-tests-against-darktable-cli.md)). How to run the checks is in [standards/testing.md](../standards/testing.md) and the `golden-tests` skill; what each part of the engine tests is [engine.md](engine.md#testing)'s.

### The rules a change keeps

- **Image quality is judged by golden-image ΔE2000 tests** with per-case tolerances, never by eye. A change to a baseline is a deliberate, reviewed decision, its size measured and stated.
- **References are darktable-cli's, at the reference release,** pinned by one constant: the harness refuses another version (decision 3). They come from darktable's official build, never one compiled for the local CPU (decision 103). A machine that switches builds deletes `target/golden` first. The cases of an operation ported from a commit of darktable's master, `temperature` and `channelmixerrgb` first, render with that commit's nightly build instead, named by `DARKTABLE_MASTER_CLI`, and Lens correction's and Rotate and perspective's with darktable's 5.8.0 package, named by `DARKTABLE_NEXT_CLI` ([The golden-image harness](#the-golden-image-harness-during-the-migration)).
- **A case's tolerance is a mean ΔE2000, a max and a count of pixels over the max,** the count 0 by default. A count above 0 is only for geometry's pixels on the photo's edge, with its reason in the port spec.
- **The whole pipeline's bar** is a mean ΔE2000 of at most 0.01 and at most 0.01% of pixels over 2.3 (decision 62).
- **A departure from darktable is agreed and listed in its spec,** kept behind a setting only the golden harness reaches, with an invariant test and its size measured (decision 63).
- **An operation of Apertrust's own has no darktable render,** so four checks hold it: a CPU reference, its tool's invariants table, the gradient check and Apertrust's baselines (decision 131).
- **Every tool has an invariants table, every row a test.** A switched tool that is off renders byte for byte as no edit. A tool on by default, turned off, renders byte for byte as the default pipeline without its operations ([tools/README.md](tools/README.md#invariants)).
- **Every operation with derivatives passes the gradient check** against finite differences, and forward against reverse mode. A case with no gradient port, such as flip's and grain's, reports "no gradient port", which is no pass. `ashift`'s cases declare no gradient slot, since the photo's moving edge keeps whole renders from matching ([ports/ashift.md](ports/ashift.md#gradients)).
- **Hosted CI cannot run darktable-cli,** so a pull request that changes a kernel or a port pastes the results of the golden and gradient checks.
- **Test photos are downloaded and never committed** (AGENTS.md). A small fixture is force-added only when a test needs it.
- **A test is never weakened to pass.** A tolerance is not widened, and a snapshot is not accepted, to make a check pass ([standards/testing.md](../standards/testing.md)).

### The kinds of check

| Check | What it holds | Detail |
| --- | --- | --- |
| Golden cases | Each ported operation against darktable-cli by ΔE2000 | [The golden-image harness](#the-golden-image-harness-during-the-migration) |
| Whole-pipeline test | The raw.pixls.us samples through the whole pipeline against darktable-cli's 16-bit render, Phase 1's exit (decision 62) | [engine.md](engine.md#testing) |
| Gradient check | Every operation's derivatives against finite differences | [ai.md](ai.md#the-differentiable-pipeline) |
| Invariants | Each tool's invariants table, and the engine's own | [tools/README.md](tools/README.md) |
| Raw corpus | rawler's output pinned on 40 samples, so each update is deliberate | [standards/testing.md](../standards/testing.md) |
| Own operations | An operation with no darktable module, Tones' `tones` the first | [Operations of Apertrust's own](#operations-of-apertrusts-own) |
| Decode of other images | darktable-cli's decoder as the reference for non-raws (decision 111, planned) | [Images other than raws](#images-other-than-raws) |
| Tools turned off | Six cases, one per tool on by default turned off (decision 115) | [Tools on by default turned off](#tools-on-by-default-turned-off) |
| Another GPU | A GPU the harness cannot run beside, compared with one it can | [On another GPU or a device](#on-another-gpu-or-a-device) |
| Release files | A build reads the files an earlier build wrote (decision 148) | [The files a user keeps](#the-files-a-user-keeps) |

### How the references change

Apertrust migrates darktable's colour science in Phases 0 to 3 (decision 2). Until the migration ends, darktable-cli's renders are the references. From then on the baselines are Apertrust's own renders, taken at the commit that completes the migration, and each change to one is a deliberate, reviewed decision. The one exception is the decoders of images other than raws, which stay against darktable-cli. Nothing of darktable is ever loaded or linked, and edits made with the migrated tools carry over exactly ([The migration, then Apertrust's own way](#the-migration-then-apertrusts-own-way)).

### Where its code lives

- **`apertrust-golden`** (`crates/golden`): the harness, with `cases.rs`, `darktable.rs` (`REFERENCE_VERSION`) with `darktable/lensfun.rs`, which pins darktable-cli to its package's Lensfun database, `delta_e.rs`, `finite_differences.rs`, `render.rs`, the per-port cases in `ports/`, the raw stage's checks, and `white_balance_measure`.
- **Tests beside what they test,** with a shared fixture in the crate's `testing` module. `crates/operations/tests/` holds the slot-order and naga tests.
- **`crates/app/tests/fixtures/releases/<version>/`** and `src/tests/release_files.rs` hold the release files' check.
- **Scripts:** `tools/fetch-cube-plus-plus.py`, `tools/fetch-darktable-edits.sh` and `tools/android-cli.sh`.
- **Read first:** [standards/testing.md](../standards/testing.md) before a test or the golden harness, [standards/darktable.md](../standards/darktable.md) before a port, [standards/checks.md](../standards/checks.md) for what to run.

### Built and planned

- **Built:** the golden-image harness against darktable-cli with per-operation cases, the raw stage's checks, and the whole-pipeline exit test (27 of its 29 raws pass). Also the gradient check, every tool's invariants tables as tests, and Tones' operation against its CPU reference (decision 131).
- **Planned:** homelab GPUs as self-hosted runners, published results and the baselines after the migration.
- **Open:** where the baselines after the migration are kept, and how darktable's Linux builds compare across x86 CPUs ([Open questions](#open-questions)).

### Checking a change

```sh
cargo run --release -p apertrust-golden -- run CASE        # a kernel's ΔE2000 against darktable
cargo run --release -p apertrust-golden -- gradient CASE   # its derivatives
cargo run --release -p apertrust-golden -- pipeline        # Phase 1's exit test
cargo test --workspace
```

`gradient --synthetic` needs no raws. `APERTRUST_TEST_IMAGES` names darktable's integration-test images. `pipeline` needs the raw.pixls.us corpus, and a case may name one of its raws, `Make/Model/file`. [standards/testing.md](../standards/testing.md) has the rest.

## Details

### Status

**Built:**

- the golden-image harness against darktable-cli with per-operation cases;
- the raw stage's checks;
- the whole-pipeline exit test;
- the gradient check;
- every tool's invariants tables as tests;
- Tones' operation against its CPU reference, by its invariants table and by the gradient check (decision 131).

**Planned:**

- homelab GPUs as self-hosted runners;
- published results;
- the baselines after the migration.

**Where the checks stand:**

- Every golden case (`apertrust-golden run`) but the `lensfun-*` ones passes on the M4 and on the Radeon 780M, the 780M's against darktable's official AppImage (decision 103), and so does every gradient check. The `lensfun-*` cases are measured on the M4 only; a Linux run needs the AppImage's database found, by `DARKTABLE_NEXT_LENSFUN` or `APPDIR` ([The golden-image harness](#the-golden-image-harness-during-the-migration)). `rgblevels-average`'s black point, stepped one-sided at its bound of 0, is so far checked on an RTX 5060 only.
- `gradient --synthetic` skips as sweep-blind (`ports::sweep_blind`):
  - the primaries' hues and purities;
  - `channelmixerrgb-from-wb-unprepared`'s x, a kink at the clip;
  - `rgblevels-average`'s black, whose one-sided steps reach the sweep's darkest level.
- The whole-pipeline exit test passes 27 of its 29 raws ([roadmap.md](roadmap.md#phase-1-engine-and-command-line)).
- lavapipe binds at most 128 MiB at once, less than the 61 MP raw's 233 MiB mosaic. So such passes run in row strips and the rest in tiles (decision 14), byte-identical on the M4 at that limit.

**The checks:**

- **Golden cases:** each ported operation against darktable-cli by ΔE2000 ([below](#the-golden-image-harness-during-the-migration)); an operation of Apertrust's own against its own reference instead ([below](#operations-of-apertrusts-own)).
- **The whole-pipeline test,** Phase 1's exit: the raw.pixls.us samples through the whole pipeline against darktable-cli's 16-bit render (decision 62; [engine.md](engine.md#testing), The whole pipeline).
- **The gradient check:** every operation's derivatives against finite differences, and forward against reverse mode ([ai.md](ai.md#the-differentiable-pipeline), rule 5).
- **Invariants:** each tool's invariants table, every row a test ([tools/README.md](tools/README.md)), and the engine's own invariants, a tool at its defaults or off leaving the render byte for byte as it was.
- **The raw corpus:** rawler's output pinned on the 40 samples, so each update is deliberate.

### The migration, then Apertrust's own way

Decision 2. Apertrust migrates darktable's colour science in Phases 0 to 3. The migration ends once, for the whole project, when every darktable module of the first pass is in the app and passes its comparisons, at the end of Phase 3 ([roadmap.md](roadmap.md)).

- Until then darktable-cli's renders are the references, as below.
- From then on the baselines are Apertrust's own renders, taken at the commit that completes the migration, and each change to one is a deliberate, reviewed decision, its size measured and stated. Apertrust may then evolve its processing on its own and claims no dependency on darktable.
- **The one exception:** darktable-cli stays the reference for the decoders of images other than raws, what a file holds. They are compared on the decoded samples before any processing, within 1/255 a sample and at most 1% of samples off. It is never the reference for the processing, whose baselines are Apertrust's (decision 111; [Images other than raws](#images-other-than-raws)).
- Nothing of darktable is ever loaded or linked, before or after, and edits made with the migrated tools carry over exactly.
- **Tools of Apertrust's own design in the first pass** (decision 131):
  - a darktable tool with a page of Apertrust's own, as Exposure, counts as its darktable module and is compared with darktable as any port;
  - a tool over an operation of Apertrust's own, as Tones, counts neither way: its operation is tested as [below](#operations-of-apertrusts-own) and never run on an unedited photo, so no darktable comparison changes.

### Operations of Apertrust's own

Decision 131. An operation with no darktable module behind it, Tones' `tones` the first, has no darktable render to match. Four checks hold it instead:

| Check | In place of | What it holds |
| --- | --- | --- |
| Its CPU reference | The golden cases | The kernel's output against the operation's Rust CPU version, a test reference only, on the synthetic images and the corpus, within a tolerance its tool page gives |
| Its tool's invariants table | The darktable match | Every row a test ([tools/README.md](tools/README.md#invariants)): off and untouched exact, and the operation's own promises, as Tones' response, monotonic order, commuting with Exposure, chromaticity, no rim and texture ([tools/tones.md](tools/tones.md#invariants)) |
| The gradient check | Nothing: a port has it too | Its derivatives against finite differences, and forward against reverse mode, as for every operation |
| Apertrust's baselines | darktable-cli's references | Once it ships: its response, the values its invariants' tests hold, pinned at the release that ships it, and its renders on the corpus once [the baselines after the migration](#open-questions) are kept; each change to one a deliberate, reviewed decision with its size stated |

- **Its gradient cases have no image:** no darktable render is behind them, so they name only the operation's values (`cases::OWN`, Tones' `tones` and `tones-mixed`), and `apertrust-golden gradient --synthetic` alone runs them, on the synthetic sweep.
- **Its tool is switched,** off on a new photo, so the default pipeline, the golden cases and Phase 1's exit test never run it.
- **A retune after it ships is a new tool version,** and an edit made with an earlier version keeps that version's maths, so its baselines stay as they were.
- **No departure rule:** decision 63's rule is for ports; every change to an operation of Apertrust's own is a baseline change once it ships.

#### Estimators of Apertrust's own

Decision 156: its readout and estimator built with their tests, both tools' use built with their invariant rows, and the measurement. An estimate of Apertrust's own inside a ported tool, White Balance's and Colour Calibration's auto adjust the first, writes ordinary values, so no render of it needs a baseline. It is held instead by:

- its readout against the readout's CPU reference;
- the estimator's tests on synthetic grids;
- its tools' invariant rows;
- a measurement against a public set with measured lights, recorded in the tool pages. The angular error between the estimated light and the measured one in camera RGB is given as its median, mean and worst quarter, beside the camera's as-shot coefficients and grey-world.

The set is Cube++ (Canon 550D and 600D raws with a SpyderCube's two lights each in `gt.csv`, CC BY 4.0, credited in [White Balance](tools/white-balance.md#auto-adjust-on-cube)); NUS 8-camera once its terms are confirmed. A retune changes no edit, auto adjust's values being the edit's own.

- **The subset:** 459 raws, about 12 GB of the set's 205 GB. `tools/fetch-cube-plus-plus.py` reads them out of the set's Zenodo archives by HTTP ranges, each checked by its archive's CRC-32 and size, into the git-ignored `test-images/cube-plus-plus`. They are never committed. All are photos the set gives one light (its `mean` columns), spread over both cameras and its indoor, outdoor and night scenes; `tools/cube-plus-plus/README.md` lists how.
- **The method,** `apertrust-golden white-balance-measure`:
  - each raw is decoded through `apertrust-raw`, rawprepare is run on the GPU as it gives temperature its input, and the rest runs on the CPU;
  - `chroma_grid` is counted by its CPU reference with the SpyderCube's corner masked as the set's SimpleCube++ masks it, the bottom-right 2000 × 1400 photosites of the declared image;
  - four lights are each judged against the photo's measured light by their angle in camera RGB:
    - the as-shot coefficients;
    - grey-world as built, White Balance's picker over its default area, the corner left out;
    - the estimator, a photo it finds no grey on counted at the as-shot light it leaves, and how many reported apart;
    - the neutral area found and picked: the photo in 24 × 16 regions, the largest rectangle of those mostly grey under the estimator's light, and the picker over it;
  - it prints each photo, then the median, mean and best and worst quarter of each light, overall, per camera and per scene;
  - the first photos are counted by the session's own `chroma_grid` on the GPU too, the same raw unmasked, which must give the same estimate.
- **Tuning:** a starting value is tried on the subset's even ids and judged on its odd ones (`--half tuning`, `--half held-out`), one value at a time, and changed only where it clearly helps on the odd ids. The results and what was tried are in [tools/white-balance.md](tools/white-balance.md#auto-adjust-on-cube).

### The golden-image harness, during the migration

Decision 61. For each ported operation, the same input buffer and parameters go to `darktable-cli` and to the engine, and the outputs are compared with a ΔE2000 threshold. darktable's integration-test images provide starting cases. Any darktable edit can become one, since the harness decodes darktable's parameters itself. Porting an operation becomes a well-defined task an agent loops on until the test passes.

- **References** come from darktable-cli at the reference release (decision 3), pinned by one constant: the harness refuses any other version.
  - darktable renders each case twice, with the module off and on, as full-resolution linear Rec2020 float images. The port runs on the first and must match the second, but for crop, which must match the first cut to its window, once darktable's second is found there (decision 128).
  - The port's input is what darktable's module reads (decision 168). darktable's pipe computes only the region each module asks for, and darktable renders a region otherwise than the whole image: X-Trans's demosaic at its edges, the Sony cases' ARWs and the DNG case's Leica Q2 throughout. So where the operation's geometry reads only a region of its input (`Geometry::input_region` of its whole output, the untiled plan's bounds), darktable renders that region a third time, alone, through a crop of it appended to the off sidecar. That render replaces the region in the first (`crates/golden/src/module_input.rs`), cached as a render of its own under the case's key. Four of Lens correction's Fujifilm cases, both its Sony cases, its DNG case, its Olympus case, its GH6 case and `ashift-crop` read a region; crop keeps the first, since its expected output is cut from it. It assumes that no module enabled between the case's module and the crop changes the region the crop asks for, as none of the cases' does. A region that reaches the image's far side from inside, where no crop in darktable's f32 arithmetic gives it exactly, is an error, and so is a sidecar with a custom module order.
  - colorin, which darktable keeps on, is "off" at its identity, linear Rec2020 in with no gamut clipping or blue mapping.
  - Later tone mappers are switched off in both renders, and masks removed, so the two differ only by the module.
- **darktable's official build renders them** (decision 103), never one compiled for the local CPU. darktable builds with `-O3 -ffast-math` and, unless `BINARY_PACKAGE_BUILD` is on, `-march=native`. On a Ryzen 7 8845HS such a build's tone equalizer mask differs by up to 0.06 EV. That fails the four filtered cases at means up to 0.0197 ΔE2000, where the official AppImage's passes them at 0.0013 at most. The harness checks the version, not the build, and its cache is not keyed by the build. So a machine that switches builds deletes `target/golden` first.
  - **Linux:** darktable's `Darktable-X.Y.Z-x86_64.AppImage` (`-aarch64` on Arm) from the reference release's GitHub release, unpacked with `--appimage-extract`. `DARKTABLE_CLI` names a wrapper script that sets `APPDIR` to the unpacked `squashfs-root`, sources each script in `squashfs-root/apprun-hooks/` and runs `squashfs-root/usr/bin/darktable-cli "$@"`; the AppImage's `AppRun` starts the GUI instead. The harness never looks in `/opt/darktable`, where darktable's `build.sh` installs a build compiled for the CPU; `DARKTABLE_CLI` or `PATH` names the official build.
  - **macOS:** the release's `darktable-X.Y.Z-arm64.dmg`, its `darktable.app` in `/Applications`, which the harness finds by default.
  - **Windows:** the release's `darktable-X.Y.Z-win64.exe` (`-woa64` on Arm), installed where the harness finds it by default, `C:\Program Files\darktable\bin\darktable-cli.exe`.
  - **Otherwise** a distribution's package or a local build counts only if built with `BINARY_PACKAGE_BUILD=ON` from the reference release's tag, where the official package cannot run. A port spec's results name the build when it is not the official package.
- **A second darktable-cli for a master commit** (decisions 27 and 74):
  - The cases of operations ported from a named commit of darktable's master, `temperature` and `channelmixerrgb` first at `19b8bd7bcd`, render with darktable's official nightly build of that commit, from its `nightly` pre-release.
  - It is installed apart from the reference release's (its own unpacked AppImage and wrapper, its own app folder, its own install folder) and named by `DARKTABLE_MASTER_CLI` alone, never looked for on `PATH` or at an install location.
  - Its commit and version are constants beside `REFERENCE_VERSION`, `MASTER_COMMIT` and `MASTER_VERSION` (`5.7.0+2603~g19b8bd7bcd`, as the nightly's darktable-cli reports it).
  - Each case declares its reference, `Reference::Release` or `Reference::Master`. The harness checks its version, refusing either darktable-cli as the other, and hashes it into the case's cache key, so its references never mix with the reference release's.
  - Every render gets a configuration folder of its own, so master's library schema never meets the release's.
  - `raw-run --reference master` renders darktable's side of the raw stage with it, `temperature` written at version 5 and highlight reconstruction off on both sides, its own changes on master not ported.
  - `--white-balance` sets White Balance's state on both sides: as shot with or without the late correction, camera reference, or user coefficients with it, which the reference release cannot take.
  - Every other check, the exit test included, stays on the reference release, darktable's side given the moved operations' parameters as the reference release's equivalents (decision 62).
  - darktable keeps only the latest nightly, so each machine keeps its copy of the build, and one without it takes the current nightly by moving the commit (decision 27).
- **A third darktable-cli for the next release** (decision 166): Lens correction's cases, the `lens-*` ones and the Lensfun method's `lensfun-*` ones, render with darktable's official 5.8.0 package, ahead of the reference release, and so do Rotate and perspective's `ashift-*` ones, which follow 5.8.0's warp interpolator (decision 3).
  - A `lensfun-*` case renders only once darktable's package database equals `data/lensfun/` file for file, and darktable-cli reads no other lensfun database: `XDG_DATA_HOME` is an empty folder of its own, and on macOS the render runs under `sandbox-exec`, denying Homebrew's and the system's lensfun folders; where there is no `sandbox-exec`, a case is refused while one of them exists, the Windows package's MSYS2 prefix among them (`docs/ports/lens-lensfun.md`, Test plan).
  - It is installed apart (its own unpacked AppImage and wrapper, its own app folder, its own install folder) and named by `DARKTABLE_NEXT_CLI` alone, never looked for on `PATH` or at an install location.
  - The database is looked for in this order: the folder `DARKTABLE_NEXT_LENSFUN` names (its `version_1` folder, which wins and is refused if it is no folder); `share/lensfun/version_1` beside the program, in a macOS app's `Contents/Resources` or an AppImage's or installer's tree; then `usr/share/lensfun/version_1` under `APPDIR`, if it is exported to the harness. A wrapper script sets `APPDIR` for darktable-cli only, so on Linux, with the AppImage unpacked, set `DARKTABLE_NEXT_LENSFUN=…/squashfs-root/usr/share/lensfun/version_1` or export `APPDIR=…/squashfs-root` beside `DARKTABLE_NEXT_CLI`. A `lensfun-*` case is refused, naming the variable, where none is found.
  - Its version is `NEXT_VERSION` (`5.8.0`) beside `REFERENCE_VERSION`. Each lens and ashift case declares `Reference::Next`; the harness refuses any other darktable-cli for it, and refuses 5.8.0's for the release's and master's cases, and hashes the version into the case's cache key.
  - Where 5.8.0 holds the package's default location, as on the M4 (`/Applications/darktable.app`), `DARKTABLE_CLI` names 5.6.2's, installed elsewhere.
  - `raw-run --reference next` renders darktable's side of the raw stage with it, for a raw-stage change that follows 5.8.0: `temperature` written at version 5 and highlight reconstruction off on both sides, as with `master`. Without it `raw-run` stays on the reference release, as the exit test always does.
  - `NEXT_VERSION`, `Reference::Next`, `raw-run`'s `next` and `DARKTABLE_NEXT_CLI` go when the whole project moves to 5.8.0, and the lens and ashift cases become the release's.
- **Where it runs:** locally, with renders cached in `target/`, because hosted CI cannot install the pinned darktable.
  - Hosted CI runs pre-commit's checks on one Linux runner for every pull request, and the tests on software GPUs, in three layers (decision 70):
    - lavapipe on Linux on every pull request that changes code or is labelled `full-ci`, and every night;
    - Metal on macOS on every push to main and every night, and on a pull request only where it changes a path in `.github/macos-paths.txt` or is labelled `full-ci`;
    - WARP on Windows is off for now, its suite past two hours.
  - Later, homelab machines join as self-hosted runners with darktable installed and run the suite on NVIDIA, AMD, Apple and Intel hardware.
- **Operations of several passes,** or with scratch buffers:
  - Their cases run as a one-instance plan of the engine on the case's input.
  - Their gradient check goes through the engine's dispatch of the derivative entry points of the pass that writes the output, over the scratch the forward passes left (decision 15).
  - A case of several instances of one module, darktable's in one history, runs them as a plan of the engine's instances, numbered in darktable's order (decision 140; `rgbcurve-instances`).
- **Tolerances** are per operation, not bit-exact output; a change in one vendor's result over time is a regression signal. A case's tolerance is a mean ΔE2000, a max and a count of pixels allowed over the max, 0 by default, as in `Tolerance::DARKTABLE` (decision 127). A count above 0 is only for geometry's pixels on the photo's edge. There the last bit of a position, which darktable's build and the GPU's fusing of `fma` round differently, decides whether a pixel shows the photo or 0. It is never for an algorithm that differs. The mean still applies, and each count has its reason in the port spec: rotate and perspective's cases allow three (`docs/ports/ashift.md`, Golden results). Each GPU's ΔE results are kept as a baseline so such a change shows up; the Radeon 780M already differs slightly from NVIDIA and Metal on colour balance rgb.
- **Timing:** each variant warms up for a fixed time, variants alternate instead of running in order, and GPU timestamp queries replace wall-clock time. Timing variants in order once made the second look 40% slower on the RTX 5060.
- **Results are published** where photographers can see them, and not only in the repository (decision 1). During the migration they are each operation's ΔE2000 against darktable and the whole-pipeline test, per GPU as the homelab runners produce them. After it they are each baseline change with its size. Where and in what form is not settled yet.
- **After the migration,** each case's baseline is Apertrust's render at the commit that completes it, checked by the same tolerances, per GPU. Where those baselines are kept, and what each case's input becomes, are designed before the end of Phase 3 ([Open questions](#open-questions)).

### Images other than raws

Decision 111, planned, JPEG first. Three checks against darktable-cli:

| Check | What is compared | Passes when |
| --- | --- | --- |
| The decode | darktable's loader's samples, from a render with colorin and colorout at linear Rec2020 and Orientation (`flip`) off, so both sides keep the file's own layout, against Apertrust's decode before its orientation, sample by sample | Every sample within 1/255, at most 1% of samples off |
| colorin's profiles | Golden cases on darktable's decoded image | `Tolerance::DARKTABLE` |
| The whole pipeline | JPEGs at their defaults and with tools set, as `pipeline` on raws | A mean ΔE2000 of at most 0.01, at most 0.01% of pixels over 2.3 |

**The JPEG corpus,** never committed:

- JPEGs darktable-cli exports from the raw.pixls.us samples, in sRGB, Adobe RGB, Display P3 and one LUT-based ICC profile, with chroma at 4:4:4, 4:2:2 and 4:2:0, baseline, as darktable's writer encodes them;
- copies of one export with each of the eight EXIF orientations, the tag rewritten in place, since darktable writes orientation 1;
- libjpeg-turbo's BSD-licensed test images, downloaded, which supply the progressive cases.

After the migration only the decode stays against darktable-cli.

**A format added after the migration,** tiers 2 to 6, is checked on its decode alone against darktable-cli. Its first baselines are rendered at the commit that adds its decoder, by the pipeline whose own baselines pass there. That pull request shows the decode check's numbers on the format's corpus and the renders. A first baseline replaces none, so it needs no decision of its own; every later change to it does.

### Tools on by default turned off

Decision 115, built with its step 115.5 (`apertrust-golden pipeline --off TOOL`). Six whole-pipeline cases, one per tool on by default turned off: White Balance, Highlight Reconstruction, Orientation, Exposure, Colour Calibration and Dynamic Range. Each case renders a raw.pixls.us sample as `pipeline` does, and passes within the whole pipeline's tolerance (decision 62): a mean ΔE2000 of at most 0.01, at most 0.01% of pixels over 2.3.

- The tool is turned off on Apertrust's side.
- Its module (`temperature`, `highlights`, `flip`, `exposure`, `channelmixerrgb`, `agx`) is disabled in darktable-cli's history on darktable's. White Balance's is the exception: it is written as `temperature` on at coefficients 1, user modified, what darktable's master applies with it off, since the reference release's disabled module still hands colorin the late correction (decision 27).

Each case names a sample the module acts on: a photo its camera recorded turned for Orientation, one with clipped highlights for Highlight Reconstruction. Each line also says how far turning the tool off moves Apertrust's own render.

| Tool off | Sample | ΔE2000 mean, max, share over 2.3 | Off moves Apertrust's render | Result |
| --- | --- | --- | --- | --- |
| White Balance | Canon EOS 90D | 0.001, 3.92, 0% | mean 20.2, every pixel over 2.3 | Passes, a plain skip as darktable's master's: nothing applied and no late correction (decision 27), written to the reference release as `temperature` at coefficients 1, user modified, without it |
| Highlight Reconstruction | Panasonic DC-S5M2, `P1126458_mechanical.RW2` | 0.001, 0.77, 0% | mean 0.044, 0.69% over 2.3 | Passes |
| Orientation | Fujifilm X100VI, `DSCF0074.RAF`, turned 270° | 0.001, 13.68, 0.0004% | not turned: 7728×5152 | Passes |
| Exposure | Canon EOS 90D | 0.001, 0.78, 0% | mean 21.9, 99.95% over 2.3 | Passes |
| Colour Calibration | Canon EOS 90D | 0.001, 0.57, 0% | mean 1.96, 35% over 2.3 | Passes |
| Dynamic Range | Canon EOS 90D | 0.001, 0.91, 0% | mean 3.23, 64% over 2.3 | Passes |

Measured on Linux against darktable-cli at the reference release. Of nine other samples tried for Highlight Reconstruction, only the DC-S5M2's clips where the module acts.

### darktable's edits from Play Raw

A set of real photographers' darktable edits, for checking the import of darktable's edits (decision 51) beyond darktable's integration tests. It is 34 raws from 31 cameras, Bayer and X-Trans. Each comes with the `.xmp` its photographer posted with it in Play Raw on discuss.pixls.us, under CC BY-SA 4.0 or CC BY 4.0.

Their edits use AgX, Sigmoid and Filmic, one two tone mappers, others none. They also use masks, second instances, custom and older module orders, and modules not ported yet, darktable master's among them. They are kept as their photographers made them, so most import in part. `tools/fetch-darktable-edits.sh [DIR]` downloads them, never committed, into `~/Pictures/Samples/darktable-edits` or `DIR`. [tools/darktable-edits/README.md](../tools/darktable-edits/README.md) lists each photo's thread, photographer, licence and what its edit has on. No check reads the set yet.

### On another GPU or a device

darktable-cli does not run on a tablet. So a GPU the golden harness cannot run beside is checked against one it can. The same build's exports of the same raws on both are held to the whole pipeline's bar, a mean ΔE2000 of at most 0.01 and at most 0.01% of pixels over 2.3. The first was the Adreno 750 against the RTX 5060 ([engine.md](engine.md#a-tablets-gpu)).

1. On each, export the 27 raws `pipeline` passes as 16-bit PNGs with their defaults, no edit beside them: `apertrust-cli --conf export.png.bit_depth=16 --conf export.disk.on_conflict=overwrite export RAW -o NAME.png`, overwriting so a second run does not write `NAME_01.png` beside the first. On an Android device `tools/android-cli.sh` builds the CLI, pushes it and the raws (`--raw`) to `/data/local/tmp/apertrust` and runs it there ([crates.md](crates.md#android-the-cli-on-a-device)); `adb pull` brings the PNGs back.
2. Compare each pair: `apertrust-golden compare THEIRS.png OURS.png [--heatmap diff.png]`. Two PNGs are read as `export` writes them, 16 bits in sRGB, and judged by the whole pipeline's bar, PASS or FAIL with the mean, p99, largest difference and the share over 2.3.

### Departures from darktable

Decision 63, a rule of the migration. After it, a processing change is a baseline change, and no darktable behaviour is kept behind a harness setting.

- A port's export departs from what darktable-cli exports reproducibly, which the golden cases compare, only by an agreed difference.
- darktable's behaviour then stays behind a setting only the harness reaches, never in a schema, an edit or a tool, So the golden cases still check everything else against darktable, and an invariant test checks the departure. The spec and the decision record state its size, measured, and the published results name it. Vignetting's raised cosine needs no such setting: its cases render darktable with 16-bit dithering, which takes the cosine and changes nothing else, its noise left out.
- The agreed differences are listed in their specs: grain's seed (planned), vignetting's raised-cosine fall-off, and AgX's Fit margin (darktable's dynamic range scaling) and Curve gamma. The tone equalizer has none and renders darktable's curve (decision 22).
- How smaller views compute an operation follows principle 2, the same processing at their scale measured against Apertrust's own export, not darktable's preview pipe, so it is not a departure in this sense. So does a window. darktable's demosaic, asked for a crop's window alone, interpolates its edge without neighbours and, with RCD from an odd column, changes the whole window. Apertrust renders a window as the whole photo's pixels there, and crop's golden cases and exit test compare it with darktable's render without crop, cut to the window (decision 128). A branch darktable takes on a length scaled to the pipe is taken from the full-resolution length, as darktable-cli's export takes it at any size.
- A default can differ too: it is not processing, so the comparison gives darktable Apertrust's value and needs no setting of its own. None differs today; an unedited photo's illuminant is darktable master's own, From White Balance, which the exit test writes to darktable 5.6.2 as a custom light at the coordinates it resolves to (decision 27). Colour Balance rgb is not such a default: it runs only while its tool is used, as in darktable (decision 32).
- Two kinds of difference are not departures in this sense. Their specs record them.
  - Differences within a case's tolerance (fp32 redesigns, guards, the order of arithmetic).
  - Choices where darktable's own result is not reproducible (it depends on how its binary rounds, or its solve fails).

### The files a user keeps

Decision 148's fixtures, `crates/app/tests/fixtures/releases/<version>/`, hold `settings.toml`, `state.toml`, a workspace and a sidecar as one build wrote them (`unreleased` until the first release). `src/tests/release_files.rs` reads each with the current build: no warning, every tool id and workspace name one it knows, and a write that keeps what the file held, a key no build knows included. A fixture is made by the build, never by hand but for that unknown key; a release's folder is never edited to follow a later build.

### Open questions

- **The golden harness after the migration** (decision 2), designed before the end of Phase 3, and before then for an operation of Apertrust's own once it ships, Tones' first (decision 131):
  - where Apertrust's own baselines are kept, per GPU, since full-resolution renders are too large to commit (an artefact store with checksums, or re-rendered from the commit that completes the migration);
  - what each case's input becomes, today darktable's render with the module off;
  - how a baseline change is reviewed and recorded.

  A decision of its own, with its options, once the first pass's last tools are in sight.
- **darktable's official Linux build across x86 CPUs** (decision 103): its functions marked `__DT_CLONE_TARGETS__` pick their instructions by the CPU at run time, from `default` to `avx512f`. So its references on a CPU without AVX-512 are not yet measured against those on one with it, the Ryzen 7 8845HS. Nor is it known why two ports sit further from darktable on the Radeon 780M, against the AppImage's references, than on the M4, against the macOS build's. Sigmoid is at means up to 0.37 ΔE2000 against 0.0000, and the `hazeremoval` case at 0.0994 against 0.0213, all inside `Tolerance::DARKTABLE`. Rendering one case's reference with both builds, or running both GPUs on the same reference, would tell darktable's builds apart from the GPUs (docs/ports/sigmoid.md, docs/ports/hazeremoval.md). If they differ beyond a case's tolerance, references rendered on one machine and shared are the option to weigh, together with where the baselines after the migration are kept.
- **The port's departure rule** (decision 63): a port departs from darktable only where a difference is agreed, and its spec lists each one. Where one changes what the export renders, darktable's behaviour stays behind a setting only the golden harness reaches, or, for vignetting, in darktable's own dithered render of it, and the difference's size is measured and stated; smaller views follow the export at their scale (principle 2). The agreed differences are grain's seed, vignetting's raised-cosine fall-off and AgX's dynamic range scaling and Curve y gamma; the tone equalizer has none. The rule itself is open to review.
