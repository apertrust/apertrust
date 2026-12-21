# 0148. One plan for the files a user keeps between versions

## Context

Apertrust writes several kinds of file that outlive a build: `settings.toml` (version 1 until the first release, then migrated by `MIGRATIONS`; [0043](0043-settings-and-apertrusts-folders.md), [0095](0095-the-windows-parts-named-by-their-role.md)), `state.toml`, `workspaces/<id>.toml` ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)), each photo's `.apxmp` ([0048](0048-the-apxmp-format.md)), the person's presets and styles, `.appreset` and `.apstyle` files, each holding its format version as `apertrust:preset="1"` or `apertrust:style="1"` ([0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md)), and later keywords, the library's index and the disk cache. Each has its own rules, decided one by one, and they mostly agree: a newer build's file is never overwritten, and a damaged one is set aside. What nothing says is why they agree, what a user who goes back to an older build can recover, or how a release shows it kept its promise. Before people upgrade between releases, one plan ties them together, and one test reads what an earlier release wrote.

## Decision

### Two kinds of file

- **Made by the user:** edits, settings, workspaces, state, presets and styles and, when they exist, keywords. Losing a change in them is losing the user's work, so a build never overwrites what it cannot read whole.
- **Rebuildable:** the disk cache and the library's saved index. A build may drop and make them again; it never refuses to start for one.

### What an older build does with a newer file

- **Made by the user:** reads what it knows and never writes the file.
  - The edit opens for viewing only (0048).
  - A workspace is read and never written, and `#254`'s notice says so once.
  - `settings.toml` and `state.toml` are read for the keys the build knows, and the whole file is left as it is. So a change made in the older build is kept for the run alone, and the app says so once, as for a workspace (planned: today a newer `state.toml` is read as empty, and neither file says so).
  - A file version it cannot read at all refuses to open, naming the version.
- **Rebuildable:** never reads it, never deletes it for its version alone (the limit's eviction still applies), and makes its own entries beside it.
- **Newer is told by what the file holds,** never by comparing builds' numbers, as for edits.

### What a save keeps

- **A save keeps what it does not understand:** a key, table or entry the build does not know stays in the file it writes, in `settings.toml`, `state.toml` and workspaces as in edits (0048). That is what lets an addition change no version: a setting a newer build added is still there when an older one saves. Each release's fixtures hold a key no build knows, which the test requires to survive the write.

### When a version rises

- **For a removal or a change, never an addition:** a key, option, parameter or tool removed or renamed, a range narrowed, a default changed, a meaning changed. This is the rule edits already follow (0048), made the rule of every kind. Adding a key changes no version, except for 0048's one exception, which stands. Allowing an option that older builds hold back raises a tool's version. Then they open an edit holding it view-only rather than drop the value at their next save.
- **A migration keeps the look,** one step from each version to the next, run before reading and before each write.
- **Each version has its fixture** (below); a version raised with no migration and no fixture fails review.

### Before migrating

- **A file made by the user is copied once (planned),** to `<name>.v<N>.bak` beside it, N the version the copy holds (`settings.toml.v2.bak` is a version 2 file, copied before it became 3), before the first write that migrates it. Never overwritten, never removed by the app. A person who goes back to the older build copies it over the new file.
- **A sidecar is not copied:** a copy beside every photo would fill the folder, and an older build opens the migrated edit for viewing, losing no history, since the log keeps every step. The person who needs the older build's editing keeps the sidecar from their backup, as for any file.

### Downgrades

- **What the person sees:** their edits viewing only, their settings and workspaces as the older build knows them, a notice saying which build wrote the file (planned for settings and state, as above). Nothing is lost.
- **What they recover (planned, with the `.bak`):** the `.bak` for settings and workspaces; the edit by going forward again, or from their backup of the photo's folder. Restoring the `.bak` discards the settings and workspace changes made after the migration, so a person keeps what they want from the newer file first.

### Testing

- **A folder of fixtures for each release,** `crates/app/tests/fixtures/releases/<version>/`: a `settings.toml`, `state.toml`, `workspaces/<id>.toml` and `photo.apxmp` as that build wrote them. They are made with the build itself (`apertrust-cli edit` for the sidecar, the workspace writer for a workspace), never by hand beyond removing what names a computer. The presets' and styles' files are added with their own step (below).
- **A test reads every folder with the current build** (`tests/release_files.rs`): each file reads without a warning, and every tool id and workspace name in it is one this build knows. So a fixture a rename left behind fails rather than passes quietly. Each file is also written back through the path the app writes it by:
  - the setting or the Grid changed and nothing else
  - the workspace keeping all it held (a newer build may add the tools it knows)
  - the sidecar byte for byte

  The fixtures hold a lot: many tools off their defaults, and the window, tool and export settings, each with a key no build knows. Two checks are planned, with the first retired tool and the first migration, neither of which exists yet:
  - A sidecar holding a retired tool reads with that tool's warning, named in the test beside the fixture, and writes back less its entries (0048).
  - A file a migration raised is checked by what it keeps: each value under its migrated key, and the reopened edit with every step of its history. Its version marker changes. A file the build still writes as it was stays byte for byte.

  A later build must pass the test for every earlier release, so a migration that loses a key fails here.
- **A fixture is never edited to follow a new build;** a format change adds a migration, and the next release adds its folder.
- **Until the first release,** `unreleased/` holds what `main` writes now. A change that renames or removes what it holds regenerates its files in the same pull request (decision 136's rename of the tools' ids did). The release renames it to its version, and from then on it is never edited. The release also starts a new one.

### Release notes

A release whose notes would be silent about a file is wrong when a version rose. The notes carry a line, "Files". It names each kind whose version rose in the release, what an older build does with the new file, and where the `.bak` is.

## Options considered

- **One format version for everything:** a rise for any file would be a rise for all, and each kind changes at its own pace.
- **A backup beside every sidecar:** a `.apxmp.bak` for each photo doubles the files in a folder for a case the log already covers.
- **No fixtures, only unit tests of each migration:** a migration test covers the change its author thought of; a file as a release wrote it covers the ones nobody did.

## Consequences

- **Built:** the first step, `unreleased/`'s fixtures and `release_files`'s test.
- **Planned, each its own issue:**
  - the `.bak` before a migrating write (settings and workspaces)
  - `state.toml` read for what it knows, not as empty, and `settings.toml` and `state.toml` each saying once that a newer file is never written (today a newer `state.toml` is read as empty)
  - the test's retired-tool and migrated-file checks, with the first of each
  - the "Files" line in the release notes and the rename of `unreleased` in the release workflow (#151)
  - the cache's and the index's version rule, with their kinds (0076, 0055)
  - presets and styles (0106): their files' version rule, `.bak` and fixtures, and keywords following the rules when they are built
- **Unchanged:** every per-file rule decided before, and decision 0048's meaning of "newer".
