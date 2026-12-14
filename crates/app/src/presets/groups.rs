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

//! A preset's group (decision 106; `docs/gui.md`, A tool's presets): darktable's, taken
//! from its name, `Group | Name`, split at the last ` | `, so a family of presets shows
//! under one heading in the pull-down ([`super::pull_down`]) and each keeps its own name
//! alone. A name with none is in no group.

use super::Line;

/// What separates a preset's group from its own name.
const SEPARATOR: &str = " | ";

/// `name` split into its group and its own name, split at the last ` | `: `"Portraits |
/// Warm"` is `(Some("Portraits"), "Warm")`, `"A | B | C"` is `(Some("A | B"), "C")`. A name
/// with none, or with nothing on one side of it, is in no group and is its own name whole.
pub fn split(name: &str) -> (Option<&str>, &str) {
    match name.rsplit_once(SEPARATOR) {
        Some((group, own)) if !group.trim().is_empty() && !own.trim().is_empty() => {
            (Some(group), own)
        }
        _ => (None, name),
    }
}

/// `lines` arranged for the pull-down: those in no group first, then each group in the
/// order its first line comes, its lines in their order. A group is `None` for the lines in
/// none.
pub fn arrange(lines: &[Line]) -> Vec<(Option<&str>, Vec<&Line>)> {
    let mut groups: Vec<(Option<&str>, Vec<&Line>)> = vec![(None, Vec::new())];
    for line in lines {
        let group = split(&line.name).0;
        match groups.iter_mut().find(|(own, _)| *own == group) {
            Some((_, members)) => members.push(line),
            None => groups.push((group, vec![line])),
        }
    }
    groups.retain(|(_, members)| !members.is_empty());
    groups
}

#[cfg(test)]
mod tests;
