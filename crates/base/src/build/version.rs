// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! Apertrust's version, from git as Gumka has it (decision 44): the newest
//! `release-X.Y.Z` tag at or before the commit built, `release-X.Y.Za` or `release-X.Y.Zb`
//! for an alpha or a beta. `Cargo.toml`'s version is not the app's. The `build` module
//! reads it with this in a binary's build script.

use std::path::Path;
use std::process::Command;

/// The version a build reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// `X.Y.Z` on a commit tagged `release-X.Y.Z`, `X.Y.Z+N~gHASH` N commits after it,
    /// `0.0.0+N~gHASH` before any, N then every commit; `X.Y.Za` and `X.Y.Za+N~gHASH` after
    /// `release-X.Y.Za`, an alpha's, `b` a beta's; `-dirty` after it when tracked files
    /// have changes. Or a packager's, as given.
    pub full: String,
    /// How many commits lead to this one: a number that only grows along main, for what
    /// takes numbers only. `None` when a packager gives the version.
    pub build: Option<u32>,
    /// Whether this is a development build, Apertrust Nightly, with a name, an id and a
    /// user data folder of its own (docs/settings.md, Development builds): once the history
    /// has a release tag, a build not on one, or with changes. Before the first release
    /// tag, and for a packager's version, never; a nightly package says so itself
    /// (`APERTRUST_NIGHTLY`, which the `build` module reads).
    pub dev: bool,
}

impl Version {
    /// Four numbers for what takes numbers only, as Windows' version resource does: the
    /// release's three, those `full` starts with, its stage apart (0 where it starts with
    /// none, as a packager's may), and the count of commits, 0 when unknown; each at most
    /// 65535.
    pub fn numbers(&self) -> [u16; 4] {
        let release = self.full.split(['+', '-', '~']).next().unwrap_or_default();
        let release = release.strip_suffix(STAGES).unwrap_or(release);
        let mut numbers = [0; 4];
        let mut parts = release.split('.').map(|part| part.parse::<u32>());
        if let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        {
            numbers[..3].copy_from_slice(&[x, y, z].map(clamp));
        }
        numbers[3] = clamp(self.build.unwrap_or(0));
        numbers
    }
}

/// The stages a release tag may name after its three numbers: `a` an alpha, `b` a beta.
const STAGES: [char; 2] = ['a', 'b'];

fn clamp(number: u32) -> u16 {
    u16::try_from(number).unwrap_or(u16::MAX)
}

/// The version of the checkout at `root`, the repository's top folder, unless `given`,
/// a packager's `APERTRUST_VERSION`, is set and not empty: that is used as it is. A
/// folder without git, as a source archive, a shallow clone, which has neither the tags
/// nor the history, a git that fails and a release tag that is not `release-X.Y.Z`, or
/// that with `a` or `b` after it, are errors saying why: no version is guessed.
pub fn read(root: &Path, given: Option<&str>) -> Result<Version, String> {
    if let Some(given) = given.filter(|given| !given.is_empty()) {
        return Ok(Version {
            full: given.to_owned(),
            build: None,
            dev: false,
        });
    }
    // Its own `.git` only, a folder in a worktree: a source archive unpacked inside
    // another checkout is not that checkout's commit.
    if !root.join(".git").exists() {
        return Err("no git checkout, as in a source archive; a packager sets \
                    APERTRUST_VERSION"
            .into());
    }
    from_git(|args| git(root, args))
}

/// The version from what `git` prints when run with the given arguments.
fn from_git(git: impl Fn(&[&str]) -> Result<String, String>) -> Result<Version, String> {
    if git(&["rev-parse", "--is-shallow-repository"])? == "true" {
        return Err(
            "this clone is shallow, without the tags and history the version \
                    comes from; fetch them with `git fetch --unshallow --tags`"
                .into(),
        );
    }
    let build = git(&["rev-list", "--count", "HEAD"])?
        .parse()
        .map_err(|e| format!("git's count of commits: {e}"))?;
    // Tags such as `release-notes` are not versions.
    let described = git(&[
        "describe",
        "--tags",
        "--long",
        "--abbrev=7",
        "--match",
        "release-[0-9]*",
    ]);
    let released = described.is_ok();
    let release = match described {
        Ok(described) => from_describe(&described)?,
        // No release yet, as if one were tagged before the first commit. Only then: the
        // release tags tell why describe failed, not git's message, which is translated.
        Err(failed) => {
            if !git(&["tag", "--list", "--merged", "HEAD", "release-[0-9]*"])?.is_empty() {
                return Err(failed);
            }
            format!(
                "0.0.0+{build}~g{}",
                git(&["rev-parse", "--short=7", "HEAD"])?
            )
        }
    };
    // Not `describe --dirty`, which refreshes the index and writes it back, taking its
    // lock while the person may be committing: `status` without the optional locks
    // writes nothing. Untracked files do not count, as for `describe --dirty`.
    let changes = git(&["status", "--porcelain", "--untracked-files=no"])?;
    let dirty = if changes.is_empty() { "" } else { "-dirty" };
    Ok(Version {
        // A development build once a release exists: commits after its tag, or changes.
        dev: released && (release.contains('+') || !dirty.is_empty()),
        full: format!("{release}{dirty}"),
        build: Some(build),
    })
}

/// The version from `git describe --tags --long`'s `release-X.Y.Z-N-gHASH`, the tag's
/// stage, `a` or `b`, kept after its numbers.
fn from_describe(described: &str) -> Result<String, String> {
    let mut fields = described.rsplitn(3, '-');
    let (Some(hash), Some(commits), Some(tag)) = (fields.next(), fields.next(), fields.next())
    else {
        return Err(format!("cannot read the version from {described:?}"));
    };
    let release = tag.strip_prefix("release-").unwrap_or(tag);
    let numbers = release.strip_suffix(STAGES).unwrap_or(release);
    let numbers: Vec<&str> = numbers.split('.').collect();
    let number = |n: &&str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    if numbers.len() != 3 || !numbers.iter().all(number) {
        return Err(format!(
            "the tag {tag} is not release-X.Y.Z, or that with a or b after it; delete it, \
             or tag the commit as one"
        ));
    }
    Ok(match commits {
        "0" => release.to_owned(),
        _ => format!("{release}+{commits}~{hash}"),
    })
}

/// A git command's trimmed output in the checkout at `root`, or why it failed. Git takes
/// none of its optional locks, so it never writes the index, and ignores the variables
/// a git hook running cargo would set, which point at another checkout.
pub fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_WORK_TREE")
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod tests;
