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

//! The colour profiles Input Colour Profile and Output Colour Profile list, darktable's
//! built-in ones: each option's id is its label in snake_case (decision 136), with the
//! operation's choice of that profile beside it, `apertrust_color::PROFILE_TYPES`, which
//! the bindings write.

use apertrust_color::PROFILE_TYPES;

/// Each profile's option id and the operation's choice of it, darktable's name for its
/// `dt_colorspaces_color_profile_type_t`.
const PROFILES: [(&str, &str); 17] = [
    ("embedded_matrix", "embedded_matrix"),
    ("standard_colour_matrix", "standard_matrix"),
    ("srgb", "srgb"),
    ("adobe_rgb", "adobe_rgb"),
    ("linear_rec709_rgb", "lin_rec709"),
    ("rec709_rgb", "rec709"),
    ("linear_rec2020_rgb", "lin_rec2020"),
    ("pq_rec2020_rgb", "pq_rec2020"),
    ("hlg_rec2020_rgb", "hlg_rec2020"),
    ("pq_p3_rgb", "pq_p3"),
    ("hlg_p3_rgb", "hlg_p3"),
    ("display_p3_rgb", "display_p3"),
    ("linear_prophoto_rgb", "prophoto_rgb"),
    ("linear_xyz", "xyz"),
    ("lab", "lab"),
    ("linear_infrared_bgr", "infrared"),
    ("brg", "brg"),
];

/// The operation's choice of the profile option `id`.
pub(super) fn operation_choice(id: &str) -> Option<&'static str> {
    PROFILES
        .iter()
        .find_map(|&(option, choice)| (option == id).then_some(choice))
}

/// The index of the profile option `id` among the operation's choices, the value its
/// parameter takes.
pub(super) fn operation_index(id: &str) -> Option<u32> {
    let choice = operation_choice(id)?;
    PROFILE_TYPES
        .iter()
        .position(|&profile| profile == choice)
        .map(|index| index as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_is_one_of_the_operation_s_choices_and_each_choice_once() {
        for (option, choice) in PROFILES {
            assert!(PROFILE_TYPES.contains(&choice), "{option}");
            assert_eq!(operation_choice(option), Some(choice));
        }
        let mut choices: Vec<&str> = PROFILES.iter().map(|&(_, choice)| choice).collect();
        choices.sort_unstable();
        choices.dedup();
        assert_eq!(choices.len(), PROFILES.len());
        assert_eq!(operation_index("lab"), Some(6));
        assert_eq!(operation_choice("lin_rec709"), None);
    }
}
