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

//! A text parameter's choices for its tool (decision 171): what
//! [`crate::Operation::text_choices`] gives on request, lens correction's cameras and
//! lenses from lensfun's database first. Its tool cannot build them, since
//! `apertrust-tools` reaches no operation crate, and they are too large to go out with
//! every tool state, so a client asks for them when it shows a list.

use apertrust_base::wire::Id;
use serde::{Deserialize, Serialize};

/// A text parameter's choices on a photo: those that match the photo, then every one the
/// list offers, each in the operation's order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TextChoices {
    /// The choices that match the photo, as darktable's find camera and find lens.
    pub matches: Vec<TextChoice>,
    /// Every choice the list offers, or those a typed name finds.
    pub all: Vec<TextChoice>,
}

/// One choice of a text parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextChoice {
    /// What the parameter stores when it is chosen.
    pub value: String,
    /// The heading it is listed under: a camera's or a lens's maker.
    pub group: String,
    /// What the list shows: a camera's or a lens's model.
    pub label: String,
    /// The lines of its tooltip, each a fact by id with its value.
    pub details: Vec<TextDetail>,
}

/// A fact about a [`TextChoice`], for its tooltip: its id names the words a client shows
/// before `value`, which is plain data, never translated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextDetail {
    /// snake_case: `mount`, `crop_factor`, `focal_range`.
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub value: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Choices read back as they were written, each detail's id interned.
    #[test]
    fn choices_round_trip_through_json() {
        let choice = TextChoice {
            value: "Canon EOS 40D".to_owned(),
            group: "Canon".to_owned(),
            label: "Canon EOS 40D".to_owned(),
            details: vec![TextDetail {
                id: "crop_factor",
                value: "1.6".to_owned(),
            }],
        };
        let choices = TextChoices {
            matches: vec![choice.clone()],
            all: vec![choice],
        };
        let json = serde_json::to_string(&choices).unwrap();
        assert_eq!(serde_json::from_str::<TextChoices>(&json).unwrap(), choices);
    }
}
