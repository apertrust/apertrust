# Testing

How Apertrust's code and images are tested, and what each kind of check needs. The design is in [docs/testing.md](../docs/testing.md) and [docs/engine.md](../docs/engine.md#testing); the `golden-tests` skill explains the harness. Which checks to run before a pull request is in [checks.md](checks.md); what image quality is judged against is in [darktable.md](darktable.md#correctness).

## Tests are never weakened to pass

- **Never delete, weaken, `#[ignore]` or skip a test to make a check pass,** nor widen a golden case's tolerance or accept a changed snapshot or corpus result to the same end. A test that fails is a finding: fix the code, or report it.
- **A test removed on purpose** goes in a pull request of its own that lists each one and why. A test changed with the behaviour it checks is an ordinary part of that change; a golden baseline's change is a decision ([darktable.md](darktable.md#correctness)).

## A bug fix's test

A bug fix adds a test that fails without it, unless the fixed code is a few lines a reviewer can check by reading. The test sits beside the code it tests, and its name says the behaviour that broke.

## Where tests go

Tests sit beside what they test, a fixture other modules share in the crate's `testing` module ([code.md](code.md#code-a-person-can-read)).

## The file-system boundary

The photos, sidecars, settings, cache and exports Apertrust reads and writes, and the names it makes for them, go through a few modules: the base's `fs`, `platform`, `folders`, `settings`, `cache` and `variables`, which makes names from patterns; the library's `listing`, `walk`, `index`, `sidecar` with its `xmp` text layer, `darktable`, `presets`, `import`, `copy` and `volumes`; the export's `disk`; and the engine's `sidecar`, `names`, `export_job` and `export_preview`. `.github/windows-paths.txt` lists them, to choose Windows' tests once those run in CI again (decision 70).

Their tests run on every platform with no cfg (decision 164), and make as data what a system hides from code that runs on it: two names that differ only in case, which are one file on macOS's and Windows' default disks; a name stored decomposed, as macOS gives `é` back as `e` and a combining accent; CR LF line ends in a file read as text; a Windows path's drive letter and backslashes; and a path past 260 characters. A test builds the name or the text it needs, never leaving it to the disk to fold, so Linux catches these cases on every pull request. What only the system can make, permission bits, links, names that are not text, hidden files and deep folders, `apertrust_base::testing` makes the same way on every platform.

## The app's frame tests

The app's frame tests drive its real frame (decision 120).

- **An app frame test makes the app with `App::with`** (`crates/app/src/main.rs`, from its `Parts` in `parts.rs`) and runs eframe's `ui` and `logic` through the benches (`crates/app/src/tests/benches.rs`): the session a `testing::session::Recorded` behind `SessionLink`, the platform a stand-in behind `Platform`.
- **No test copies a frame step** or makes an `App` of its own.
- **A rule that depends on time passing** is tested on the part that owns it (`ViewSync`, `Mirror::let_go`).
- **A test checks what its name says:** break the behaviour it names and it fails.
- **Each order rule of the frame has one,** in `tests/frame_steps.rs`.

## UI snapshots

- Snapshots let GPUs differ by 2/255 a channel and 2 pixels more (`kittest.toml`), so one made on any machine passes on the others; `crates/ui/tests/tolerance.rs` keeps it catching a token 3/255 off, a point's move, a lost letter.
- A changed snapshot is accepted with `UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui --test gallery` and reviewed like a golden image.

## The golden-image harness

It runs locally only; CI cannot run darktable-cli, so a pull request that changes a kernel or a port pastes the results of `apertrust-golden run CASE` and `apertrust-golden gradient CASE`.

**What it needs:**

- **darktable-cli from darktable's official build of the reference release,** never one compiled for the local CPU (decision 103):
  - on Linux, the release's AppImage, unpacked with `--appimage-extract` and run through a wrapper that sources its `apprun-hooks/`, named by `DARKTABLE_CLI` or found on `PATH`; the harness never looks in `/opt/darktable`, where darktable's `build.sh` installs a native build;
  - on macOS, the dmg's app in `/Applications`;
  - on Windows, the installer's (`DARKTABLE_CLI`, `PATH` or the platform's official install location; [docs/testing.md](../docs/testing.md#the-golden-image-harness-during-the-migration)).

  A switch of build deletes `target/golden` first.
- **For operations ported from darktable's master** (decision 27), darktable's official nightly build of that commit, installed apart and named by `DARKTABLE_MASTER_CLI`.
- **For Lens correction and Rotate and perspective,** which follow darktable 5.8.0 ahead of the reference release (decisions 3 and 166), and for `raw-run --reference next` (decision 166), darktable's official 5.8.0 package, installed apart and named by `DARKTABLE_NEXT_CLI`. Where it holds the package's default location, as `/Applications/darktable.app` on macOS, `DARKTABLE_CLI` names the reference release's.
- **darktable's integration-test images**, named by `APERTRUST_TEST_IMAGES`; `pipeline` also needs the raw.pixls.us corpus (`test-images/raw.pixls.us` or `APERTRUST_RAW_CORPUS`, names `<Make>/<Model>/<file>`), and a case's image may be a corpus raw named so; a raw missing from either is an error that says how to get it.

**What passes:** a port passes when its kernel's output is within the case's ΔE2000 tolerance of darktable's; `gradient` checks the Slang derivatives against finite differences and forward against reverse mode.

```sh
export APERTRUST_TEST_IMAGES=~/Developer/darktable/src/tests/integration/images
cargo run --release -p apertrust-golden -- list
cargo run --release -p apertrust-golden -- render [CASE...]             # cached in target/golden
cargo run --release -p apertrust-golden -- run [CASE...] [--heatmaps DIR]   # run our kernels, check, time
cargo run --release -p apertrust-golden -- gradient [CASE...] [--explain] [--synthetic]
cargo run --release -p apertrust-golden -- raw-passthrough [IMAGE...]   # darktable vs rawler, no port needed
cargo run --release -p apertrust-golden -- raw-run [--white-balance defaults|as-shot|camera-reference|user] [--reference release|master|next] [IMAGE...]   # the raw stage and colorin vs darktable: the reference release's build (the default), the master build or 5.8.0's
cargo run --release -p apertrust-golden -- raw-defaults [IMAGE...]      # darktable's rawprepare defaults vs ours
cargo run --release -p apertrust-golden -- pipeline [IMAGE...]          # Phase 1's exit test
cargo run --release -p apertrust-golden -- pipeline IMAGE... --width W --height H [--hq BOOL --darktable-hq BOOL --upscale BOOL] [--add CASE]
cargo run --release -p apertrust-golden -- pipeline --off TOOL [IMAGE...]          # a tool on by default turned off, its module disabled in darktable's history
cargo run --release -p apertrust-golden -- pipeline IMAGE... --automatic PERCENTILE,TARGET   # Exposure in automatic mode on both sides, darktable's deflicker
cargo run --release -p apertrust-golden -- crop-default IMAGE...         # Crop on at its defaults, against darktable's history entry with no parameters
cargo run --release -p apertrust-golden -- export RAW -o OUT.png [--darktable-xmp FILE] [--add CASE]... [--width W --height H --hq BOOL]
cargo run --release -p apertrust-golden -- white-balance-measure [ID...] [--half tuning|held-out]   # the light estimate on Cube++ against grey-world and as shot (decision 156)
cargo run --release -p apertrust-golden -- compare EXPECTED.pfm ACTUAL.pfm --case NAME --heatmap diff.png
cargo run --release -p apertrust-golden -- compare THEIRS.png OURS.png [--heatmap diff.png]   # two GPUs' 16-bit exports, the exit bar
cargo test --release -p apertrust-golden -- --ignored            # end-to-end check of the harness
```

`pipeline` with a size, `--add` and `export` are described in [docs/crates.md](../docs/crates.md), `apertrust-golden`. `tools/compare-cpu.sh` times darktable-cli against Apertrust on one machine into `target/compare-cpu/results.md` ([commands.md](commands.md)).

## The raw corpus

`apertrust-raw` decodes with rawler, a decoder in Rust (decision 23). 40 raw.pixls.us samples pin its output, so updating rawler is deliberate: a change to what it decodes is accepted with `APERTRUST_BLESS=1` and its diff reviewed.

Fixes pending upstream:

- Sony's lossy ARWs seed their dither from 16 bits where rawspeed uses 24 (the A1 and A6400 fail the exit test until then);
- the Nikon Z 9's white point is 15520 where the Z 8 and later have 15892;
- the Samsung NX1's black level is 0 where the data floors near 128.

```sh
tools/fetch-raw-corpus.sh                                   # ~1.8 GB into test-images/raw.pixls.us
cargo test --release -p apertrust-raw -- --ignored             # compare with tests/corpus/expected.txt
APERTRUST_BLESS=1 cargo test --release -p apertrust-raw -- --ignored   # accept a change, then review the diff
tools/fetch-darktable-edits.sh [DIR]                        # ~1 GB of Play Raw raws with their darktable edits into ~/Pictures/Samples/darktable-edits (docs/testing.md)
tools/fetch-cube-plus-plus.py [DIR]                         # ~12 GB of Cube++'s raws with measured lights into test-images/cube-plus-plus (decision 156)
```

## Test photos and models

Test photos and AI models are downloaded, never committed (see `.gitignore`); local test raws go in `test-images/`, which git ignores. Force-add a small fixture only when a test needs it.
