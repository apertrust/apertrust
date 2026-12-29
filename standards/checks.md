# Checks

What to run before a pull request, what the hooks run for an agent, and what CI runs (decision 70). [CONTRIBUTING.md](../CONTRIBUTING.md#checks) says how to install pre-commit and what each of its checks does.

## Before a pull request

Run the checks for what you changed, and say in the pull request what ran and what did not; a check that did not run is never reported as passed.

```sh
cargo build --workspace
cargo test --workspace                     # GPU tests need an adapter; software ones count
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
tools/clippy.sh [--all]                    # clippy for this platform; --all: Linux, Windows, macOS and Android (with the NDK, ANDROID_NDK_HOME), as CI, from any machine
tools/build-api-docs.sh [--open]           # API docs into target/doc; a rustdoc warning fails, as in CI
cargo deny check                           # licences, advisories; before adding a dependency
                                           # (install: cargo install --locked cargo-deny)
pre-commit run --all-files                 # the quick checks of .pre-commit-config.yaml (CONTRIBUTING.md, Checks)
pre-commit run --hook-stage manual --all-files   # every check, tools/clippy.sh --all and the API docs too; never the tests
                                           # (install: pipx install pre-commit, or uv tool install pre-commit)
pre-commit run ui-strings --all-files      # an English literal in interface code, tools/check-ui-strings.sh (CI)
pre-commit run platform-paths --all-files  # a platform cfg outside the platform modules, or missing from .github/macos-paths.txt or windows-paths.txt (CI)
tools/check-platform-paths.sh --os macos --changed REVS   # the files a diff changes that the list covers
pre-commit run build-script-cfgs --all-files   # a build script's platform #[cfg], unmarked, that clippy elsewhere never sees
pre-commit run crate-deps --all-files      # a crate depending on one its layer does not allow, tools/check-crate-deps.py (CI)
pre-commit run code-size --all-files       # a file, struct or inline test module past its prompt with no reason, tools/check-code-size.py (CI)
tools/credits.sh [--check]                 # CREDITS.md and licences/components.md, the licences' texts, from Cargo.lock;
                                           # --check fails when either is stale (CI)
                                           # (install: cargo install --locked cargo-about --version 0.9.3 --features cli)
```

**What else a change needs:**

- **a kernel or a port:** its golden and gradient checks, where it has them, run locally, their results pasted in the pull request ([testing.md](testing.md#the-golden-image-harness)), and `tools/build-kernels.sh --check` ([gpu.md](gpu.md#commands));
- **a decoder change:** the raw corpus ([testing.md](testing.md#the-raw-corpus));
- **a UI change:** the snapshots, reviewed like golden images ([testing.md](testing.md#ui-snapshots));
- **a platform `cfg`:** only in a platform module ([code.md](code.md#platform-code)), which `.github/macos-paths.txt` and `.github/windows-paths.txt` cover by glob; `tools/check-platform-paths.sh` fails on one anywhere else;
- **macOS** is tested locally on every change.

## The hooks

The hooks are in `.claude/settings.json`, their scripts in `.claude/hooks/` (they need `jq`):

- a Rust file Claude writes or edits is formatted with rustfmt;
- an edit to a `.slang` file regenerates the WGSL and validates every kernel with naga; an edit to generated WGSL is refused with a pointer to its source;
- at the end of a turn, pre-commit's quick checks on the files it changed (`pre-commit run --files`; without pre-commit, `cargo fmt --check` where Rust changed); where it changed Rust, the kernels, the engine or the golden harness, clippy for this platform, then the golden checks, ΔE and gradients where `APERTRUST_TEST_IMAGES` is set (put it in `.claude/settings.local.json`), otherwise `gradient --synthetic`.

Failures send Claude back to fix them; changes made before the turn never trigger them.

## CI

CI runs in three layers (decision 70).

- **`ci.yml`,** on every pull request and push to main: every check of `.pre-commit-config.yaml` on every file (`pre-commit`: the quick checks, cargo-deny among them, and, but for a docs-only change, clippy for Linux, Windows, macOS and Android from the Linux runner and the API docs), and the tests on Linux (lavapipe), and on macOS (Metal) for main's pushes and a pull request that changes a path in `.github/macos-paths.txt` or is labelled `full-ci` (decision 70). A push whose tests fail opens the `nightly-tests-failed` issue, so a break only macOS shows is fixed before the next pull request that runs macOS merges. Windows' tests (WARP) are off for now: they ran past two hours.
- **`full-ci`:** a pull request labelled `full-ci` runs every check even when it changes only docs; a label starts no run, so re-run the jobs after adding it.
- **Docs only:** a pull request whose every file is in `.github/docs-only-paths.txt` skips clippy, the API docs, the tests and CodeQL, and `tools/check-docs-paths.sh` fails when code reads a file that list matches.
- **`nightly-tests.yml`** runs the tests on Linux and macOS every night, opening an issue labelled `nightly-tests-failed` when they fail or are cancelled and closing it when they pass, through `tools/report-tests.sh`, as main's pushes do; both call `tests.yml`.
- **`timing.yml`,** run by hand, times a 61 MP export and exposure changes on lavapipe and WARP.
- **`nightly-builds.yml`,** each night main has changed, builds Apertrust Nightly's packages on each platform and publishes them as the `nightly` pre-release, moving its tag ([docs/packaging.md](../docs/packaging.md#nightly-builds)).
- **`release.yml`,** when a `release-X.Y.Z` tag is pushed, builds a release's packages the same way and drafts the release ([docs/packaging.md](../docs/packaging.md#releases)); it and `nightly-builds.yml` both call `packages.yml`, which holds the builds.
- **Every job has a timeout,** and a new push cancels a pull request's run in progress.
- **Also run:** `codeql.yml`, `scorecard.yml` (OpenSSF) and `dco.yml` (fails a pull request with a commit lacking its author's `Signed-off-by:`); `project-bugs.yml` gives an issue labelled `bug`, or of the type Bug, the type Bug and puts it in the planning board's Bugs column, but for one In Progress, Needs Review or Done, through the `PROJECT_TOKEN` secret; SonarQube Cloud's automatic analysis checks each pull request (`.sonarcloud.properties`); and CodeRabbit reviews each one, its comments answered before merging ([pull-requests.md](pull-requests.md#answering-coderabbit)).
- **Actions are pinned by commit SHA,** the version in a comment; Dependabot updates cargo and the actions weekly. Issue forms and the pull request template are in `.github/`.
