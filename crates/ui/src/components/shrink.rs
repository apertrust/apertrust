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

//! Names that share a line too short for them, as a section's tabs and a dropdown row's
//! label and option do (`docs/gui.md`, A section's tabs and Choice rows): each shrinks in
//! proportion to its width, darktable's `label / (label + value)`, but none below its
//! floor, its first two characters and …, a name of one or two characters staying whole;
//! what the floored names cannot give up is taken from the longer ones.

use egui::{Color32, FontId, Painter};

/// A name's width on one line and the least it keeps when the line is too short for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shrinkable {
    pub width: f32,
    pub least: f32,
}

impl Shrinkable {
    /// `text` in `font`: its first two characters and … at least, or all of it where that
    /// is no wider.
    pub fn of(painter: &Painter, text: &str, font: &FontId) -> Shrinkable {
        let width = width_of(painter, text, font);
        let least = if text.chars().count() > 2 {
            let start: String = text.chars().take(2).chain(['…']).collect();
            width_of(painter, &start, font).min(width)
        } else {
            width
        };
        Shrinkable { width, least }
    }
}

/// Each of `names`' widths on a line `room` wide: their own where they all fit; otherwise
/// in proportion to them, but none below its least, the rest shared among the others in
/// proportion to theirs. Where even the leasts don't fit, they share `room` in proportion.
pub(crate) fn shares(names: &[Shrinkable], room: f32) -> Vec<f32> {
    let room = room.max(0.0);
    if names.iter().map(|name| name.width).sum::<f32>() <= room {
        return names.iter().map(|name| name.width).collect();
    }
    let leasts: f32 = names.iter().map(|name| name.least).sum();
    if leasts >= room {
        let scale = if leasts > 0.0 { room / leasts } else { 0.0 };
        return names.iter().map(|name| name.least * scale).collect();
    }
    // Hold at its least each name its proportional share would take below it, until the
    // others' shares all clear theirs; the leasts fit, so one always does.
    let mut held = vec![false; names.len()];
    loop {
        let (kept, free) =
            names
                .iter()
                .zip(&held)
                .fold((0.0, 0.0), |(kept, free), (name, &held)| {
                    if held {
                        (kept + name.least, free)
                    } else {
                        (kept, free + name.width)
                    }
                });
        let scale = (room - kept) / free;
        let mut more = false;
        for (name, held) in names.iter().zip(&mut held) {
            if !*held && name.width * scale < name.least {
                *held = true;
                more = true;
            }
        }
        if !more {
            return names
                .iter()
                .zip(&held)
                .map(|(name, &held)| if held { name.least } else { name.width * scale })
                .collect();
        }
    }
}

/// `text`'s width on one line in `font`.
pub(crate) fn width_of(painter: &Painter, text: &str, font: &FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER)
        .size()
        .x
}

#[cfg(test)]
mod tests {
    use super::{Shrinkable, shares};

    fn name(width: f32, least: f32) -> Shrinkable {
        Shrinkable { width, least }
    }

    #[test]
    fn names_that_fit_keep_their_widths() {
        let names = [name(30.0, 20.0), name(10.0, 10.0)];
        assert_eq!(shares(&names, 50.0), vec![30.0, 10.0]);
    }

    #[test]
    fn names_that_clear_their_leasts_shrink_in_proportion() {
        let names = [name(60.0, 20.0), name(40.0, 20.0)];
        assert_eq!(shares(&names, 50.0), vec![30.0, 20.0]);
    }

    /// A short name kept at its least, the long one giving up what it cannot, and a name
    /// held in a second round once the first's hold has shrunk the rest further.
    #[test]
    fn a_name_never_goes_below_its_least_and_the_longer_ones_give_way() {
        let names = [name(20.0, 20.0), name(180.0, 30.0)];
        assert_eq!(shares(&names, 100.0), vec![20.0, 80.0]);
        // At 100 of 200 the first is held at 30; the rest's 70 of 170 takes the second
        // to 16.5, under its 17, so it is held too, and the third has 53.
        let names = [name(30.0, 30.0), name(40.0, 17.0), name(130.0, 20.0)];
        let got = shares(&names, 100.0);
        assert_eq!(&got[..2], &[30.0, 17.0]);
        assert!((got[2] - 53.0).abs() < 1e-4, "{got:?}");
    }

    #[test]
    fn leasts_that_do_not_fit_share_the_room_in_proportion() {
        let names = [name(40.0, 30.0), name(100.0, 10.0)];
        assert_eq!(shares(&names, 20.0), vec![15.0, 5.0]);
        assert_eq!(shares(&names, -5.0), vec![0.0, 0.0]);
    }
}
