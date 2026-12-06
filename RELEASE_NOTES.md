<!--
The notes of the release in development, filled as pull requests merge (docs/packaging.md,
Release notes). At the release they become its description on GitHub and, planned, its
page on apertrust.org; at the start of the next cycle this file is blanked again.

Adding a line:
- One line, or two short sentences, for photographers: what they can now do, in the
  interface's words. No crates, types or decision numbers.
- Under the section its pull request's labels give (below), ending with the pull
  request: "(#1234)". Several pull requests of one feature share one line: "(#1234,
  #1240)".
- A pull request with nothing a person sees, CI or a refactor, gets no line.

At the release: check that every merged pull request that needs a line has one; fill the
opening, Highlights, Before you update, Cameras' rawler version, Known issues, Installing
and Thanks; then delete the other sections left empty and every comment (docs/packaging.md,
Release notes).
-->

# Apertrust 0.1.0

<!-- Two or three sentences: what this release is for, and who should try it. -->

## Highlights

<!-- At the release: three to five things a photographer notices, each in a sentence,
with a screenshot in the release on GitHub. -->

## Before you update

<!-- Always filled, straight after the highlights, since a photographer's edits depend on it.
- Edits: whether edits from the last release open and render as they did, and whether
  this release's edits open in the last. "Edits from X.Y.Z open and render as they did."
  when nothing changed. The first release says instead whether Apertrust Nightly's edits
  open in it.
- How photos render: each change, from the pull requests labelled `baseline change`, with
  the tools it touches and how a photo looks different.
- Anything removed, or to be removed in the next release, and what to use instead.
- Systems: a system or GPU no longer supported, or one to be dropped in the next
  release. -->

## New tools

Each ported from darktable X.Y.Z.

<!-- Labelled `port`: "Haze removal, darktable's haze removal module. (#1234)". X.Y.Z
above is REFERENCE_VERSION in crates/golden/src/darktable.rs, filled at the release. -->

## Editing

<!-- `scope: tools`: a tool's controls, presets, pickers and what it does to the photo. -->

## Viewer and interface

<!-- `scope: ui`: the Viewer, the Toolbar, the Tools panel, the Browser, menus, keys,
Settings, themes and accessibility. -->

## Library and import

<!-- `scope: library`: folders, Libraries, sidecars, ratings and labels, Import. -->

## Export

<!-- `scope: export`. -->

## Speed and memory

<!-- Labelled `performance`, or `scope: engine`, with a number where there is one: "A
61-megapixel raw exports in 2.1 s on an M4, from 3.4 s. (#1234)". -->

## Cameras

<!-- `scope: raw`. At the release, first the rawler version; then the cameras newly read,
and those that no longer are, from the raw corpus's expectations. -->

## Command line

<!-- `scope: cli`: apertrust-cli's commands and flags. -->

## Fixed

<!-- Labelled `bugfix` or `bug`: what a person hit, as they would have seen it, "Undo no
longer skips a rating changed in the Browser. (#1234)". A fix of something no release
had gets no line, so the first release has none. -->

## Known issues

<!-- Always filled: what a person may hit, with its issue and a way round it where there
is one. "None known." when there are none. -->

## Translations

<!-- Labelled `translation`: each language added or updated, and who translated it. -->

## For packagers

<!-- `scope: packaging`: package names, files, dependencies and requirements that changed. -->

## Installing

<!-- At the release, as it is:

The packages are below, with their checksums in `SHA256SUMS`. They are not signed yet:
[Installation](https://github.com/apertrust/apertrust#installation) says how to install
each and open it the first time. On a Mac or a Linux computer, one command downloads,
checks and installs it:

    curl -q --proto '=https' --proto-redir '=https' -fsSL https://raw.githubusercontent.com/apertrust/apertrust/main/tools/install.sh | bash

What each system needs: [Requirements](https://github.com/apertrust/apertrust#requirements). -->

## Thanks

<!-- At the release: everyone whose pull request, translation, report or test went into
it, by their GitHub name. -->

## Every change

[The pull requests merged for 0.1](https://github.com/apertrust/apertrust/pulls?q=is%3Apr+is%3Amerged+milestone%3A0.1)

<!-- From the second release on, the comparison with the release before:
https://github.com/apertrust/apertrust/compare/release-A.B.C...release-X.Y.Z -->
