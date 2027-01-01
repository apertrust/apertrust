# Commands

How to build, run and package Apertrust. The checks are in [checks.md](checks.md), the kernels' commands in [gpu.md](gpu.md#commands), the golden harness's and the raw corpus's in [testing.md](testing.md). Every CLI flag is described in [docs/crates.md](../docs/crates.md), `apertrust-cli`.

## The CLI

```sh
cargo run -p apertrust-cli -- gpu [--adapter NAME] [--backend auto|dx12|vulkan]   # adapters, and the one the engine opens
cargo run -p apertrust-cli -- info FILE              # decode a raw, show its metadata
cargo run --release -p apertrust-cli -- edit FILE [--set TOOL.CONTROL=VALUE] [--reset TOOL.CONTROL] [--param OP.PARAM=VALUE] [--reset-param OP.PARAM] [--enable TOOL] [--disable TOOL] [--clear] [--note TEXT]
cargo run -p apertrust-cli -- history FILE [--undo | --redo | --go-to N | --compress | --truncate | --discard]   # list, or one move
cargo run --release -p apertrust-cli -- export FILE... [-o PATTERN] [--preset NAME] [--width W --height H --hq BOOL --upscale BOOL] [--set ...] [--param ...] [--skip OP] [--tile N] [--runs N]
cargo run --release -p apertrust-cli -- preview FILE [--width W --height H] [--exposure EV] [--png OUT] [--join OPERATION] [--scopes[=totals|histogram|waveform|vectorscope]]
cargo run --release -p apertrust-cli -- -d perf preview FILE --zoom FACTOR [--at X,Y] [--pans N] [--changes N] [--change OPERATION.PARAM=FROM:TO] [--done [--pan-after]] [--idle SECONDS] [--toggle TOOL] [--png OUT]   # the zoomed view (decision 99)
cargo run --release -p apertrust-cli -- -d perf preview FILE --beside-export ROUNDS [--changes N] [--interval MS]
cargo run --release -p apertrust-cli -- -d perf preview FILE --changes N --change OP.PARAM=FROM:TO [--drags N]   # a drag's steps timed (spike G1), as ashift.rotation=0.5:3, held, frozen and lowered as the session's, `--drags` making it N times from its start, a later drag taking the trials' verdicts, then the last step's frame against the release's in ΔE2000, not compared where the step was held or lowered, and with no step at `--changes 0` (decisions 16, 132 and 176; `--conf engine.lower_slow_drags=false`: not lowered; `--conf engine.freeze_slow_drags=false`: not frozen)
cargo run --release -p apertrust-cli -- import SOURCE [--folder DIR] [--subfolder PATTERN] [--name NAME] [--dry-run]   # a card's or folder's new photos
cargo run --release -p apertrust-cli -- library scan DIR                       # one folder's raws, sidecars, edits
cargo run -p apertrust-cli -- [--cache-dir DIR] cache info                     # the disk cache's folder, limit and sizes
cargo run -p apertrust-cli -- [--cache-dir DIR] cache clear [KIND...]          # thumbnails, pipelines; none: every limited kind
cargo run --release -p apertrust-cli -- --max-binding 128 export FILE -o OUT.png   # as on lavapipe
cargo run -p apertrust-cli -- --conf engine.memory_budget=1024 -d settings gpu     # a setting for one run
cargo run --release -p apertrust-mcp -- --headless [--access view|edit] [--user-data-dir DIR]   # the MCP server over stdio, a session of its own (docs/crates.md, apertrust-mcp)
tools/android-cli.sh [--no-build] [--raw FILE]... gpu|export ...   # the CLI on an Android device over adb, API 24 (docs/crates.md, Android)
tools/compare-cpu.sh [--raws 40d,7rv,xt5] [--paths dt-cpu,dt-opencl,software,gpu] [--runs N]
tools/compare-cpu.sh --raws 7rv --add toneequal-eigf,bilat [--size PX --hq BOOL] [--wait-quiet PERCENT] --runs 5
```

- **`edit`** changes `FILE.apxmp` beside the raw, which `export` and `preview` start from, one step of its history per tool it writes; **`history`** lists that history, or makes one move on the file, as the app's would ([docs/history.md](../docs/history.md#the-cli)).
- **`export`** follows darktable-cli's size flags, format and file-on-disk rules (decision 56).
- **`compare-cpu.sh`** times darktable-cli against Apertrust on one machine into `target/compare-cpu/results.md` ([docs/crates.md](../docs/crates.md), `apertrust-golden`).

## The app and the design system

```sh
cargo run --release -p apertrust -- [--user-data-dir DIR] [FILE... | FOLDER]   # raws alone, together, the first
                                                          # active, or a folder, as a drop of them (decision 46)
cargo run --release -p apertrust -- --safe-mode           # graphics card and API at Automatic for this run
cargo run -p apertrust -- --help                          # the app's command line
cargo run --release -p apertrust -- --list-adapters [auto|dx12|vulkan]   # Settings' helper: an API's adapters as lines, no window
cargo run -p apertrust -- --list-help-topics              # every Help topic the app opens, one a line, no window (decision 97)
APERTRUST_LOSE_DEVICE=5 cargo run -p apertrust              # debug build only: the window's device destroyed after 5 s, to see the message a lost
                                                          # graphics device gives and the app end with status 3 (decision 145)
cargo run -p apertrust-ui --example gallery    # tokens, themes, icons, components
UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui --test gallery   # accept changed snapshots; review them like golden images
```

**One app instance and one window per user data folder** (decision 89; [docs/gui.md](../docs/gui.md#instances-and-windows)):

- on Windows and Linux a second start on the folder hands its files to the running app and exits; on macOS LaunchServices sends opens to the running app, and a second start, from a terminal say, is refused;
- one with flags for one run (`--safe-mode`, `--conf`, `-d`, a `--cache-dir` naming another cache folder than the instance's) is refused everywhere, a `--cache-dir` naming the instance's own still handing off, so a run with flags while the app is open needs its own `--user-data-dir`;
- the CLI takes no lock.

## Every binary

- **Debug domains,** darktable-style, on stderr: `-d gpu|raw|pipe|perf|memory|golden|settings|control|event` (`signal` an alias), `-d all`, `-d verbose`; with one on, a banner comes first.
- **`--version` (`-V`)** prints the version and commit, libraries, GPU backends and where to report bugs (decision 44).
- **Settings.** `--user-data-dir DIR` (or `--config-dir`, `--configdir`, `APERTRUST_USER_DATA_DIR`; else the platform's folder) holds `settings.toml`; the CLI only reads it. `--cache-dir DIR` (or darktable's `--cachedir`, `APERTRUST_CACHE_DIR`; else `<user data>/cache` for a user data folder given, else the platform's cache folder) names the cache folder (decision 76). `--conf KEY=VALUE` sets one for this run only, as darktable's does (decision 43). The rules for each are in [docs/crates.md](../docs/crates.md) (`apertrust-cli`, and the app's settings file).

## Packaging

The packages on each platform are described in [docs/packaging.md](../docs/packaging.md).

```sh
tools/package.sh [--finder-layout] [--nightly] # this platform's packages into target/package/<target>/out;
                                           # --nightly: Apertrust Nightly's, as the nightly builds are
                                           # (install: cargo install --locked cargo-packager --version 0.11.8;
                                           # on Linux, cargo-generate-rpm --version 0.21.1 too)
tools/package.sh --snap [--nightly]        # on Linux, the snap too, from the tarball, as apertrust[-nightly]-<version>-linux-amd64.snap
                                           # (snapcraft and LXD: docs/packaging.md, Building one)
tools/package.sh --snap-from TARBALL [--nightly]   # the snap of a tarball made earlier, beside it, with no build (the nightly builds' snap jobs)
tools/package.sh --android [--nightly]     # the experimental Android app's APK, from any desktop, signed with the key
                                           # APERTRUST_ANDROID_KEYSTORE names, else the debug APK (docs/packaging.md, Android)
                                           # (install: cargo install --locked cargo-ndk --version 4.1.2; the NDK and SDK)
tools/package.sh --check-versions          # the packages' versions from the build's on its cases, ~a or ~b for a stage (CI)
tools/build-icons.sh                       # the app icon's PNGs, .icns and .ico from its SVGs; commit them
tools/build-dmg-background.sh              # the disk image's background.tiff from its SVG, on a Mac; commit it (docs/packaging.md)
tools/install.sh [--nightly]               # install or update Apertrust, or Apertrust Nightly, on this Mac or Linux computer
tools/update-list.sh DIR VERSION BASE_URL  # a build's version list, update.toml, beside its packages in DIR; CI signs it (docs/packaging.md)
```

## Versions

Versions come from git tags (decision 44), not `Cargo.toml`:

- `git tag release-X.Y.Z` on a commit of main builds as `X.Y.Z`, later commits as `X.Y.Z+N~gHASH`;
- an alpha's `release-X.Y.Za` as `X.Y.Za`, a beta's `release-X.Y.Zb` as `X.Y.Zb`, until a plain release tag ends the stage.

The full rules are in [docs/crates.md](../docs/crates.md), `apertrust-base`.
