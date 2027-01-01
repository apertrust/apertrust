# 0003. The reference is darktable's latest stable release

## Context

During the migration ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)) every port is written from darktable's source and compared with darktable-cli's renders. Which darktable is the reference, and where does its version number live? A number written throughout the prose and code would have to be rewritten at every release, and references from two releases must never mix.

## Decision

**The reference is darktable's latest stable release,** followed until the migration ends. It is 5.6.2 until the planned move to 5.8.0, now the latest, made for every port as one piece of work (below).

**Prose, commands and comments say "the reference release"**, "darktable-cli" or just "darktable". A version number appears only as data:

1. `REFERENCE_VERSION` in `crates/golden/src/darktable.rs`: the constant the golden harness checks darktable-cli against, refusing any other version, and hashes into its caches. A port on a newer release names its version in a second constant beside it, used the same way for its cases alone (Lens correction's `NEXT_VERSION`). `tools/compare-cpu.sh` reads it, and the `port-module` skill builds the source tag from it (`$DT_TAG`, `release-` and the number).
2. Each operation manifest's provenance (`release`, `commit`): the release its port was written from.
3. darktable's own file paths, blob ids, checksums and commit ids.

**A port reads darktable's source at the reference release's tag,** never a newer checkout.

**A port may take a newer release as its own reference where the maintainer names it,** ahead of the move of the whole project. Lens correction is ported from 5.8.0, tag `release-5.8.0`, commit f3d053079a (0166). This is a bridge until the whole project moves, kept as small as it can be:

- the port's spec header, its manifest's provenance and its golden cases name that release;
- the harness renders those cases with that release's darktable-cli, `NEXT_VERSION` beside `REFERENCE_VERSION`, and every other case with the reference release's;
- the shared code it reads stays at the reference release, unless the port needs the newer behaviour and the other ports are unaffected.

When the whole project moves, the newer release becomes the reference release, and the bridge's constant and its cases' separate darktable-cli go.

Two exceptions are ported from darktable's master, at a commit their port specs name:

- White Balance's and Colour Calibration's processing, `temperature` and `channelmixerrgb` and the late correction colorin and highlight reconstruction complete ([0027](0027-both-of-darktables-white-balances.md)), from the commit `19b8bd7bcd`, which 5.8.0 holds. It is followed to 5.8.0's tag, and its cases are rendered by 5.8.0's package on the bridge above;
- masks and retouch ([0074](0074-masks-ported-from-darktables-master.md)), until a stable release holds Flexi. No mask case exists yet. Their cases will be rendered by darktable's official nightly build of the commit ([0103](0103-golden-references-from-darktables-official-build.md)), a master build the harness gains with that port.

**Following a new release is its own piece of work:**

1. Re-render the golden references with the new release's darktable-cli.
2. Review each ported darktable module's upstream changes, the diff between the two tags, and follow their bug fixes and behaviour changes.
3. Rerun the checks.
4. Update the constant, each manifest's provenance and each port spec's header.

Until that is done the harness refuses the new darktable-cli, so references from two releases never mix.

The rule ends with the migration.

## Options considered

- A pinned release named everywhere: says one version where the intent is the latest trusted one, and every mention changes at each release.
- darktable's master for the whole project: moves between releases (new parameter versions the stable release cannot read), so the references would shift under the baselines. A named commit of it serves only the two exceptions above, the first already held by 5.8.0.
- One reference release for every port, with no port ahead: a port started after a release would be written to code darktable has already replaced, and rewritten at the move.

## Consequences

- Behaviour does not depend on how the docs name the release; the harness renders against the constant's version.
- The `port-module` skill's "Following an upstream darktable change" holds the steps above.
- [standards/darktable.md](../../standards/darktable.md#the-reference-release) names the current number once, beside the constant `REFERENCE_VERSION` that holds it.
