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

//! Decision 44's versions in their order, as `build::Version::full` writes them: by the
//! release's three numbers, then its stage, an alpha before a beta before the release,
//! as Linux's packages sort `~a` and `~b`, then the commits after its tag.

/// A version in decision 44's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Version {
    release: [u32; 3],
    stage: Stage,
    /// The commits after the tag, `N` of `+N~gHASH`; 0 on the tag itself.
    commits: u32,
}

/// A release's stage, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Alpha,
    Beta,
    Release,
}

impl Version {
    /// `X.Y.Z`, `X.Y.Za` or `X.Y.Zb`, each with `+N~gHASH` N commits after its tag and
    /// `-dirty` after that; the hash and `-dirty` count for nothing. `None` for anything
    /// else, as a packager's own version.
    pub(super) fn parse(version: &str) -> Option<Self> {
        let version = version.strip_suffix("-dirty").unwrap_or(version);
        let (release, commits) = match version.split_once('+') {
            None => (version, 0),
            Some((release, built)) => {
                let (count, hash) = built.split_once('~')?;
                let hash = hash.strip_prefix('g')?;
                if !hash.bytes().all(|b| b.is_ascii_hexdigit()) || hash.is_empty() {
                    return None;
                }
                (release, number(count)?)
            }
        };
        let (numbers, stage) = if let Some(numbers) = release.strip_suffix('a') {
            (numbers, Stage::Alpha)
        } else if let Some(numbers) = release.strip_suffix('b') {
            (numbers, Stage::Beta)
        } else {
            (release, Stage::Release)
        };
        let mut parts = numbers.split('.');
        let release = [
            number(parts.next()?)?,
            number(parts.next()?)?,
            number(parts.next()?)?,
        ];
        if parts.next().is_some() {
            return None;
        }
        Some(Version {
            release,
            stage,
            commits,
        })
    }
}

/// `text` as a number of digits alone, no sign or space.
fn number(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}
