# Testing

How Apertrust knows its images are right: image quality judged by measurement, never by eye. The golden-image harness came before any engine code, because image quality, not feature count, is the hard part. How to run the checks is in AGENTS.md and the `golden-tests` skill; what each part of the engine tests is [engine.md](engine.md#testing)'s.

**Status.** Built: the golden-image harness against darktable-cli with per-operation cases, the raw stage's checks, the whole-pipeline exit test, the gradient check, every tool's invariants tables as tests, and Tones' operation against its CPU reference, by its invariants table and by the gradient check (decision 131). Planned: homelab GPUs as self-hosted runners, published results and the baselines after the migration.

**The checks:**

- **Golden cases:** each ported operation against darktable-cli by ΔE2000 ([below](#the-golden-image-harness-during-the-migration)); an operation of Apertrust's own against its own reference instead ([below](#operations-of-apertrusts-own)).
- **The whole-pipeline test,** Phase 1's exit: the raw.pixls.us samples through the whole pipeline against darktable-cli's 16-bit render (decision 62; [engine.md](engine.md#testing), The whole pipeline).
- **The gradient check:** every operation's derivatives against finite differences, and forward against reverse mode ([ai.md](ai.md#the-differentiable-pipeline), rule 5).
- **Invariants:** each tool's invariants table, every row a test ([tools/README.md](tools/README.md)), and the engine's own invariants, a tool at its defaults or off leaving the render byte for byte as it was.
- **The raw corpus:** rawler's output pinned on the 40 samples, so each update is deliberate.

## The migration, then Apertrust's own way

Decision 2. Apertrust migrates darktable's colour science in Phases 0 to 3. The migration ends once, for the whole project, when every darktable module of the first pass is in the app and passes its comparisons, at the end of Phase 3 ([roadmap.md](roadmap.md)).

- Until then darktable-cli's renders are the references, as below.
- From then on the baselines are Apertrust's own renders, taken at the commit that completes the migration, and each change to one is a deliberate, reviewed decision, its size measured and stated. Apertrust may then evolve its processing on its own and claims no dependency on darktable.
- **The one exception:** darktable-cli stays the reference for the decoders of images other than raws, what a file holds, compared on the decoded samples before any processing, within 1/255 a sample and at most 1% of samples off; never for the processing, whose baselines are Apertrust's (decision 111; [Images other than raws](#images-other-than-raws)).
- Nothing of darktable is ever loaded or linked, before or after, and edits made with the migrated tools carry over exactly.
- **Tools of Apertrust's own design in the first pass** (decision 131): a darktable tool with a page of Apertrust's own, as Exposure, counts as its darktable module and is compared with darktable as any port; a tool over an operation of Apertrust's own, as Tones, counts neither way, its operation tested as [below](#operations-of-apertrusts-own) and never run on an unedited photo, so no darktable comparison changes.

## Operations of Apertrust's own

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

## The golden-image harness, during the migration

Decision 61. For each ported operation, the same input buffer and parameters go to `darktable-cli` and to the engine, and the outputs are compared with a ΔE2000 threshold. darktable's integration-test images provide starting cases, and any darktable edit can become one, since the harness decodes darktable's parameters itself. Porting an operation becomes a well-defined task an agent loops on until the test passes.

- **References** come from darktable-cli at the reference release (decision 3), pinned by one constant: the harness refuses any other version. darktable renders each case twice, with the module off and on, as full-resolution linear Rec2020 float images; the port runs on the first and must match the second, but for crop, which must match the first cut to its window, once darktable's second is found there (decision 128). colorin, which darktable keeps on, is "off" at its identity, linear Rec2020 in with no gamut clipping or blue mapping. Later tone mappers are switched off in both renders, and masks removed, so the two differ only by the module.
- **darktable's official build renders them** (decision 103), never one compiled for the local CPU. darktable builds with `-O3 -ffast-math` and, unless `BINARY_PACKAGE_BUILD` is on, `-march=native`; on a Ryzen 7 8845HS such a build's tone equalizer mask differs by up to 0.06 EV, failing the four filtered cases at means up to 0.0197 ΔE2000, where the official AppImage's passes them at 0.0013 at most. The harness checks the version, not the build, and its cache is not keyed by the build, so a machine that switches builds deletes `target/golden` first.
  - **Linux:** darktable's `Darktable-X.Y.Z-x86_64.AppImage` (`-aarch64` on Arm) from the reference release's GitHub release, unpacked with `--appimage-extract`. `DARKTABLE_CLI` names a wrapper script that sets `APPDIR` to the unpacked `squashfs-root`, sources each script in `squashfs-root/apprun-hooks/` and runs `squashfs-root/usr/bin/darktable-cli "$@"`; the AppImage's `AppRun` starts the GUI instead. The harness never looks in `/opt/darktable`, where darktable's `build.sh` installs a build compiled for the CPU; `DARKTABLE_CLI` or `PATH` names the official build.
  - **macOS:** the release's `darktable-X.Y.Z-arm64.dmg`, its `darktable.app` in `/Applications`, which the harness finds by default.
  - **Windows:** the release's `darktable-X.Y.Z-win64.exe` (`-woa64` on Arm), installed where the harness finds it by default, `C:\Program Files\darktable\bin\darktable-cli.exe`.
  - **Otherwise** a distribution's package or a local build counts only if built with `BINARY_PACKAGE_BUILD=ON` from the reference release's tag, where the official package cannot run. A port spec's results name the build when it is not the official package.
- **A second darktable-cli for a master commit** (decisions 27 and 74): the cases of operations ported from a named commit of darktable's master, `temperature` and `channelmixerrgb` first at `19b8bd7bcd`, render with darktable's official nightly build of that commit, from its `nightly` pre-release, installed apart from the reference release's (its own unpacked AppImage and wrapper, its own app folder, its own install folder) and named by `DARKTABLE_MASTER_CLI` alone, never looked for on `PATH` or at an install location. Its commit and version are constants beside `REFERENCE_VERSION`, `MASTER_COMMIT` and `MASTER_VERSION` (`5.7.0+2603~g19b8bd7bcd`, as the nightly's darktable-cli reports it), and each case declares its reference, `Reference::Release` or `Reference::Master`, whose version the harness checks, refusing either darktable-cli as the other, and hashes into the case's cache key, so its references never mix with the reference release's. Every render gets a configuration folder of its own, so master's library schema never meets the release's. `raw-run --reference master` renders darktable's side of the raw stage with it, `temperature` written at version 5 and highlight reconstruction off on both sides, its own changes on master not ported; `--white-balance` sets White balance's state on both sides, as shot with or without the late correction, camera reference, or user coefficients with it, which the reference release cannot take. Every other check, the exit test included, stays on the reference release, darktable's side given the moved operations' parameters as the reference release's equivalents (decision 62). darktable keeps only the latest nightly, so each machine keeps its copy of the build, and one without it takes the current nightly by moving the commit (decision 27).
- **Where it runs:** locally, with renders cached in `target/`, because hosted CI cannot install the pinned darktable. Hosted CI runs pre-commit's checks on one Linux runner for every pull request, and the tests on software GPUs, in three layers (decision 70): lavapipe on Linux and Metal on macOS on every pull request that changes code or is labelled `full-ci`, and every night; WARP on Windows is off for now, its suite past two hours. Later, homelab machines join as self-hosted runners with darktable installed and run the suite on NVIDIA, AMD, Apple and Intel hardware.
- **Operations of several passes,** or with scratch buffers, run their cases as a one-instance plan of the engine on the case's input, and their gradient check through the engine's dispatch of the derivative entry points of the pass that writes the output, over the scratch the forward passes left (decision 15).
- **Tolerances** are per operation, not bit-exact output; a change in one vendor's result over time is a regression signal. A case's tolerance is a mean ΔE2000, a max and a count of pixels allowed over the max, 0 by default, as in `Tolerance::DARKTABLE` (decision 127). A count above 0 is only for geometry's pixels on the photo's edge, where the last bit of a position, which darktable's build and the GPU's fusing of `fma` round differently, decides whether a pixel shows the photo or 0, never for an algorithm that differs; the mean still applies, and each count has its reason in the port spec: rotate and perspective's cases allow three (`docs/ports/ashift.md`, Golden results). Each GPU's ΔE results are kept as a baseline so such a change shows up; the Radeon 780M already differs slightly from NVIDIA and Metal on colour balance rgb.
- **Timing:** each variant warms up for a fixed time, variants alternate instead of running in order, and GPU timestamp queries replace wall-clock time. Timing variants in order once made the second look 40% slower on the RTX 5060.
- **Results are published** where photographers can see them, not only in the repository (decision 1): during the migration, each operation's ΔE2000 against darktable and the whole-pipeline test, per GPU as the homelab runners produce them; after it, each baseline change with its size. Where and in what form is not settled yet.
- **After the migration,** each case's baseline is Apertrust's render at the commit that completes it, checked by the same tolerances, per GPU. Where those baselines are kept, and what each case's input becomes, are designed before the end of Phase 3 ([Open questions](#open-questions)).

## Images other than raws

Decision 111, planned, JPEG first. Three checks against darktable-cli:

| Check | What is compared | Passes when |
| --- | --- | --- |
| The decode | darktable's loader's samples, from a render with colorin and colorout at linear Rec2020 and Orientation (`flip`) off, so both sides keep the file's own layout, against Apertrust's decode before its orientation, sample by sample | Every sample within 1/255, at most 1% of samples off |
| colorin's profiles | Golden cases on darktable's decoded image | `Tolerance::DARKTABLE` |
| The whole pipeline | JPEGs at their defaults and with tools set, as `pipeline` on raws | A mean ΔE2000 of at most 0.01, at most 0.01% of pixels over 2.3 |

**The JPEG corpus,** never committed: JPEGs darktable-cli exports from the raw.pixls.us samples, in sRGB, Adobe RGB, Display P3 and one LUT-based ICC profile, with chroma at 4:4:4, 4:2:2 and 4:2:0, baseline, as darktable's writer encodes them; copies of one export with each of the eight EXIF orientations, the tag rewritten in place, since darktable writes orientation 1; and libjpeg-turbo's BSD-licensed test images, downloaded, which supply the progressive cases. After the migration only the decode stays against darktable-cli.

**A format added after the migration,** tiers 2 to 6, is checked on its decode alone against darktable-cli. Its first baselines are rendered at the commit that adds its decoder, by the pipeline whose own baselines pass there. That pull request shows the decode check's numbers on the format's corpus and the renders. A first baseline replaces none, so it needs no decision of its own; every later change to it does.

## Tools on by default turned off

Decision 115, built with its step 115.5 (`apertrust-golden pipeline --off TOOL`). Six whole-pipeline cases, one per tool on by default turned off: White balance, Highlight reconstruction, Orientation, Exposure, Colour calibration and AgX. Each renders a raw.pixls.us sample as `pipeline` does, the tool turned off on Apertrust's side and its module (`temperature`, `highlights`, `flip`, `exposure`, `channelmixerrgb`, `agx`) disabled in darktable-cli's history on darktable's, but White balance's, written as `temperature` on at coefficients 1, user modified, what darktable's master applies with it off, since the reference release's disabled module still hands colorin the late correction (decision 27), and passes within the whole pipeline's tolerance (decision 62): a mean ΔE2000 of at most 0.01, at most 0.01% of pixels over 2.3. Each case names a sample the module acts on: a photo its camera recorded turned for Orientation, one with clipped highlights for Highlight reconstruction. Each line also says how far turning the tool off moves Apertrust's own render.

| Tool off | Sample | ΔE2000 mean, max, share over 2.3 | Off moves Apertrust's render | Result |
| --- | --- | --- | --- | --- |
| White balance | Canon EOS 90D | 0.001, 3.92, 0% | mean 20.2, every pixel over 2.3 | Passes, a plain skip as darktable's master's: nothing applied and no late correction (decision 27), written to the reference release as `temperature` at coefficients 1, user modified, without it |
| Highlight reconstruction | Panasonic DC-S5M2, `P1126458_mechanical.RW2` | 0.001, 0.77, 0% | mean 0.044, 0.69% over 2.3 | Passes |
| Orientation | Fujifilm X100VI, `DSCF0074.RAF`, turned 270° | 0.001, 13.68, 0.0004% | not turned: 7728×5152 | Passes |
| Exposure | Canon EOS 90D | 0.001, 0.78, 0% | mean 21.9, 99.95% over 2.3 | Passes |
| Colour calibration | Canon EOS 90D | 0.001, 0.57, 0% | mean 1.96, 35% over 2.3 | Passes |
| AgX | Canon EOS 90D | 0.001, 0.91, 0% | mean 3.23, 64% over 2.3 | Passes |

Measured on Linux against darktable-cli at the reference release. Of nine other samples tried for Highlight reconstruction, only the DC-S5M2's clips where the module acts.

## On another GPU or a device

darktable-cli does not run on a tablet, so a GPU the golden harness cannot run beside is checked against one it can: the same build's exports of the same raws on both, held to the whole pipeline's bar, a mean ΔE2000 of at most 0.01 and at most 0.01% of pixels over 2.3. The first was the Adreno 750 against the RTX 5060 ([engine.md](engine.md#a-tablets-gpu)).

1. On each, export the 27 raws `pipeline` passes as 16-bit PNGs with their defaults, no edit beside them: `apertrust-cli --conf export.png.bit_depth=16 --conf export.disk.on_conflict=overwrite export RAW -o NAME.png`, overwriting so a second run does not write `NAME_01.png` beside the first. On an Android device `tools/android-cli.sh` builds the CLI, pushes it and the raws (`--raw`) to `/data/local/tmp/apertrust` and runs it there ([crates.md](crates.md#android-the-cli-on-a-device)); `adb pull` brings the PNGs back.
2. Compare each pair: `apertrust-golden compare THEIRS.png OURS.png [--heatmap diff.png]`. Two PNGs are read as `export` writes them, 16 bits in sRGB, and judged by the whole pipeline's bar, PASS or FAIL with the mean, p99, largest difference and the share over 2.3.

## Departures from darktable

Decision 63, a rule of the migration. After it, a processing change is a baseline change, and no darktable behaviour is kept behind a harness setting.

- A port's export departs from what darktable-cli exports reproducibly, which the golden cases compare, only by an agreed difference.
- darktable's behaviour then stays behind a setting only the harness reaches, never in a schema, an edit or a tool, so the golden cases still check everything else against darktable and an invariant test checks the departure. The spec and the decision record state its size, measured, and the published results name it.
- The agreed differences are listed in their specs: grain's seed and vignetting's raised-cosine fall-off (both planned), and AgX's dynamic range scaling and Curve y gamma. The tone equalizer has none and renders darktable's curve (decision 22).
- How smaller views compute an operation follows principle 2, the same processing at their scale measured against Apertrust's own export, not darktable's preview pipe, so it is not a departure in this sense. So does a window: darktable's demosaic, asked for a crop's window alone, interpolates its edge without neighbours and, with RCD from an odd column, changes the whole window; Apertrust renders a window as the whole photo's pixels there, and crop's golden cases and exit test compare it with darktable's render without crop, cut to the window (decision 128). A branch darktable takes on a length scaled to the pipe is taken from the full-resolution length, as darktable-cli's export takes it at any size.
- A default can differ too: it is not processing, so the comparison gives darktable Apertrust's value and needs no setting of its own. None differs today; an unedited photo's illuminant is darktable master's own, From White balance, which the exit test writes to darktable 5.6.2 as a custom light at the coordinates it resolves to (decision 27). Colour balance rgb is not such a default: it runs only while its tool is used, as in darktable (decision 32).
- Differences within a case's tolerance (fp32 redesigns, guards, the order of arithmetic), and choices where darktable's own result is not reproducible (it depends on how its binary rounds, or its solve fails), are not departures in this sense; their specs record them.

## Open questions

- **The golden harness after the migration** (decision 2), designed before the end of Phase 3, and before then for an operation of Apertrust's own once it ships, Tones' first (decision 131): where Apertrust's own baselines are kept, per GPU, since full-resolution renders are too large to commit (an artefact store with checksums, or re-rendered from the commit that completes the migration); what each case's input becomes, today darktable's render with the module off; and how a baseline change is reviewed and recorded. A decision of its own, with its options, once the first pass's last tools are in sight.
- **darktable's official Linux build across x86 CPUs** (decision 103): its functions marked `__DT_CLONE_TARGETS__` pick their instructions by the CPU at run time, from `default` to `avx512f`, so its references on a CPU without AVX-512 are not yet measured against those on one with it, the Ryzen 7 8845HS. Nor is it known why two ports sit further from darktable on the Radeon 780M, against the AppImage's references, than on the M4, against the macOS build's: sigmoid at means up to 0.37 ΔE2000 against 0.0000, and the `hazeremoval` case at 0.0994 against 0.0213, all inside `Tolerance::DARKTABLE`. Rendering one case's reference with both builds, or running both GPUs on the same reference, would tell darktable's builds apart from the GPUs (docs/ports/sigmoid.md, docs/ports/hazeremoval.md). If they differ beyond a case's tolerance, references rendered on one machine and shared are the option to weigh, together with where the baselines after the migration are kept.
- **The port's departure rule** (decision 63): a port departs from darktable only where a difference is agreed, and its spec lists each one. Where one changes what the export renders, darktable's behaviour stays behind a setting only the golden harness reaches and the difference's size is measured and stated; smaller views follow the export at their scale (principle 2). The agreed differences are grain's seed, vignetting's raised-cosine fall-off and AgX's dynamic range scaling and Curve y gamma; the tone equalizer has none. The rule itself is open to review.
