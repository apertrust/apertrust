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

//! The facts the mirror keeps the latest of by their `through` (`docs/events.md`,
//! Numbers): the selection, the view, the rating, the Metadata fields, the history, and the
//! Export tool's preview. A fact tells the session's state as of the latest command it
//! includes; one told through an earlier command than the one kept arrived late and is
//! dropped, and one told through the same command replaces it, as an open sends its
//! history again once live. The rule is [`takes`], written once; what a fact adds to it
//! stays where the fact is kept: the rating and the Metadata fields replaced by another
//! photo's whatever its `through`, the history taken only while a photo is open.

/// Whether a fact told through the command numbered `told` replaces the one kept, told
/// through `kept`: always where none is kept, else where it is the same command's or a
/// later one's; an earlier one's arrived late.
pub fn takes(kept: Option<u64>, told: u64) -> bool {
    kept.is_none_or(|kept| told >= kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing kept: the first fact, whatever its number, the view's or a photo's history's
    /// first.
    #[test]
    fn with_nothing_kept_the_first_fact_is_taken() {
        assert!(takes(None, 0));
        assert!(takes(None, 7));
    }

    /// An earlier command's fact arrived late; a later one's replaces the one kept.
    #[test]
    fn an_earlier_fact_is_dropped_and_a_later_one_taken() {
        assert!(!takes(Some(4), 3));
        assert!(takes(Some(4), 5));
    }

    /// The same command's fact replaces the one kept, in the order it arrives: two facts of
    /// one kind can tell the same `through` (`docs/events.md`, Numbers), as an open's
    /// history sent again once it is live.
    #[test]
    fn the_same_command_s_fact_is_taken() {
        assert!(takes(Some(4), 4));
    }
}
