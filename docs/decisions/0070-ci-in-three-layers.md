# 0070. CI in three layers

## Context

Apertrust runs on Windows, macOS and Linux ([0006](0006-two-programs-on-three-desktop-platforms.md)), and its tests need a GPU. GitHub's hosted runners have none, so the tests run on software GPUs ([0007](0007-a-software-gpu-instead-of-a-cpu-path.md)): lavapipe on Linux, WARP on Windows, the paravirtual Metal device on macOS. WARP is slow: the engine's tests alone take 30 minutes on it, a whole Windows run more than an hour. macOS takes 15 to 20 minutes, but GitHub's macOS runners are short: a job can wait long, or be cancelled unrun ("not acquired by Runner"), which fails the required check. Most pull requests change nothing macOS runs differently from Linux. Which tests run where, and when?

## Decision

**Three layers.**

1. **Every pull request and push to main** (`.github/workflows/ci.yml`):
   - `pre-commit`, every check of `.pre-commit-config.yaml` on every file on one Linux runner. The checks are:
     - the formatting, pre-commit's general file checks, shellcheck, actionlint, typos, cargo-deny;
     - the licence headers, the UI strings, the platform paths' guard, the documentation paths, the credits, the generated WGSL, the API docs;
     - **clippy for Linux, Windows and macOS**, `tools/clippy.sh --all`, which compiles the tests and each platform's cfg code without linking. A build script is compiled for Linux, so its code for another platform is compiled there where `cfg!()` chooses it at run time, which needs its dependencies to build on every machine;
   - **the full test suite on Linux**, on lavapipe;
   - **the full test suite on macOS**, on the runner's paravirtual Metal device, on every push to main, and on a pull request that changes a macOS-relevant path or is labelled `full-ci`. The paths are listed in `.github/macos-paths.txt`, one git glob a line. The list covers:
     - the platform code ([0164](0164-platform-code-only-in-platform-modules.md)): `apertrust-display`, `apertrust-gpu-memory`, the base's and the app's `platform` modules;
     - the GPU side, since Metal runs every kernel through naga's translation to MSL: the engine, the operations, the plugin crate, the colour crate and the generated WGSL;
     - the code chosen at run time for macOS with no cfg: the update's installers and the restart's launcher;
     - macOS packaging, the manifests, the lockfile, the toolchain, the workflows and `kittest.toml`.

   The checks are pre-commit's, so a contributor runs locally what CI runs.
2. **Windows' tests are off for now:** on WARP the suite ran past two hours even in release and one test at a time, and in parallel its Direct3D 12 devices crash. Clippy on Windows still compiles the tests. When they run again, they run on a pull request that changes a Windows-relevant path, listed in `.github/windows-paths.txt`, one git glob a line. They also run on one labelled `full-ci`. That label runs every check on a pull request that changes only docs too.

   The list is wider than the files with a platform cfg, since Windows also fails in code without one, on Unix paths in tests and CR LF in fixtures. It covers:
   - the window's platform code and the packages;
   - every crate or file that handles paths, files or folders;
   - every file with a platform cfg;
   - the manifests, the lockfile, the toolchain, `.cargo/`, `.gitattributes`, the workflows and `kittest.toml`.

   CI's `platforms` job matches the pull request's changes, from its merge base, against the list.
3. **Every night** (`.github/workflows/nightly-tests.yml`, 02:23 UTC, and by hand): the full test suite on Linux and macOS, and on Windows once its tests run again. A failed night opens an issue labelled `nightly-tests-failed`, naming the failed jobs and linking the run, or comments on the one already open, and so does a night whose tests were cancelled, as a job that gets no runner is; a night that passes closes it.

**A guard keeps the lists current.** `tools/check-platform-paths.sh` is run by pre-commit in CI and locally. It fails when a Rust source or Cargo manifest with a platform's cfg is not covered by that platform's list: for Windows any platform cfg (`cfg(windows)`, `cfg!(target_os = …)`, `cfg_attr(unix, …)`, inside `any()` or `not()` too), for macOS one naming macOS, Apple, Unix or Linux, or leaving Windows out (`not(windows)`). It also fails on a platform cfg outside the platform code's three places ([0164](0164-platform-code-only-in-platform-modules.md)), so the lists name those places by glob. With `--os macos|windows --changed REVS` it prints the files a diff changes that the list covers, which is how CI matches.

**A macOS break on main is fixed first.** A failure only macOS shows can merge from a pull request that ran Linux alone. The push's run then opens the `nightly-tests-failed` issue, as a failed night does, naming the commit, or comments on the one open, and so does a push whose macOS job got no runner, since macOS did not run at that commit; a push that passes closes it. Both use `tools/report-tests.sh`. While that issue is open, it is fixed before the next pull request that runs macOS merges, since that pull request fails on the same bug.

**A pull request that changes only documentation skips the code's checks.** It does so when every file it changes is matched by `.github/docs-only-paths.txt`. The list holds `docs/` and the top-level Markdown, the issue forms and the pull request template, less `CREDITS.md`, which code reads. Nothing under `docs/` is read by code, so every edit there skips them.

- The `platforms` job skips pre-commit's long checks, clippy and the API docs, and the tests, which report as skipped.
- CodeQL's own first job skips its analysis by the same check, main's pushes and its weekly run analysing every change still.
- `tools/check-docs-paths.sh`, in pre-commit, fails when a file the list matches is named by code in `crates/` or `tools/`.
- Main and a pull request labelled `full-ci` always run everything.

**One check is required of CI:** `ci-passed`, the last job of `ci.yml`, passes when every other job passed or was skipped and fails naming those that failed or were cancelled. The ruleset on main requires it and the DCO workflow's `signoff` alone, since a skipped matrix job or reusable workflow reports under another name than its runs.

**Every job has a timeout**: tests 90 minutes on Linux and macOS, the rest what they need. CI, CodeQL and the DCO check cancel a pull request's run in progress when a new push arrives; main's runs all finish. The tests are one reusable workflow, `.github/workflows/tests.yml`, which CI and the nightly call with their runners, so both test the same way.

## Options considered

- **The full suite on every platform for every pull request:** each pull request waits more than an hour for WARP, for bugs that are rare between nights.
- **macOS on every pull request that changes code:** most of them change nothing macOS runs differently, and each waits on, or is failed by, the scarce macOS runners.
- **A self-hosted Mac as the macOS runner:** the repository is public, so a fork's pull request would run its code on that machine.
- **Building only, with no tests on Windows or macOS:** a platform's bug found only by a user, and FXC, which only the Windows tests run ([0010](0010-fxc-on-direct3d-12-and-no-writes-at-run-time-indices.md)), never run.
- **GPU runners:** paid, and the software GPUs are what the tests must pass on anyway ([0007](0007-a-software-gpu-instead-of-a-cpu-path.md)).
- **A list of only the files with a platform cfg:** misses the Windows failures in files without one.
- **CI's own list of checks beside pre-commit's:** two lists of the same checks, which drift apart.
- **Clippy on Windows and macOS runners:** two more jobs, one on a costlier runner, for what clippy checks from Linux too, since it never links, a build script's code for Windows included, since it is chosen at run time.
- **A path filter action:** a third-party action for what `git diff` and one list do.

## Consequences

- While Windows' tests are off, a Windows-only bug, or a kernel FXC refuses, can reach main and shows only on a Windows machine. The engine's naga test still catches a kernel's write at a run-time index on every machine ([0010](0010-fxc-on-direct3d-12-and-no-writes-at-run-time-indices.md)).
- A build script's code for Windows, the app's resources in `crates/app/build.rs`, is checked by clippy on Linux but first run, with the SDK's `rc.exe`, by the nightly packages' Windows build. A build script's platform code behind `#[cfg]`, which a dependency that builds on one platform alone needs, is first compiled on that platform.
- A file that gains a platform cfg fails `pre-commit`: outside the platform code's three places always, so the cfg moves to a platform module, and otherwise until its list covers it.
- A macOS-only bug in a pull request that changes no macOS-relevant path shows on main's push, not before the merge; snapshots render the same on lavapipe and Metal, so this is rare.
- A pull request whose macOS job gets no runner can have the job's commands run on a Mac by hand, the results commented on the pull request.
- A contributor who wants every check on a pull request that changes only docs asks for the `full-ci` label ([CONTRIBUTING.md](../../CONTRIBUTING.md)). A label starts no run of its own, since such a run would cancel the one in progress: after adding `full-ci`, re-running the jobs picks it up, as CI reads the pull request's labels when it runs.
- The `full-ci` and `nightly-tests-failed` labels exist in the repository. `nightly` is kept for the nightly builds, planned ([packaging.md](../packaging.md)).
