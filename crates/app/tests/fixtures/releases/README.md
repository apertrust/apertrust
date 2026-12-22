# Release fixtures

The files a user keeps across versions, as one build wrote them: `settings.toml`,
`state.toml`, a person's own `workspaces/<id>.toml` and a photo's `.apxmp`. One folder per
release, named by its version; `unreleased` holds what `main` writes until the first
release is cut, and is renamed `0.1.0` with it (decision 148).

`src/tests/release_files.rs` reads every folder here with this build: each file reads
without a warning, every tool id and workspace name in it is one the build knows, and it is
written back through the path the app writes it by, keeping what it held. Each of the
settings, state and workspace files holds a `future_*` key or a `[future_group]` table that
no build knows, added by hand: a save must keep it. Everything else was written by the build:
`settings.toml` through the settings store, `state.toml` through `Recents`, and
`workspaces/portraits.toml` through the workspace writer.

A release's folder is never edited to follow a new build. A format change adds a
migration and the next release adds its own folder; the old one stays and must still read.
`unreleased` is the exception while no release is cut: it follows `main`, so a change
that renames or removes what it holds regenerates its files in the same pull request
(`apertrust-cli edit` for the sidecar, the workspace writer for a workspace).

`photo.apxmp` was written by `apertrust-cli edit` on a copy of `crates/raw/tests/corpus/four-by-two.jpg`
(two changes: Exposure, then Colour Balance's contrast); only its machine id and the build's
`-dirty` mark were changed by hand, so it holds no one's computer.
