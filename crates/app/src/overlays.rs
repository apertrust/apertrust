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

//! The viewer bar's Overlays button (decision 133; `docs/gui.md`, Overlays): which overlays
//! show, what the face's click does about them ([`click`]), the set it hid, for the app's
//! run, and what screen readers hear of a hide or a bring-back.
//!
//! An overlay is what is drawn over the photo to inform, never changing the edit: Guides and
//! the highlight, shadow and out of gamut clipping warnings, each with its own state and
//! action. The face turns each overlay off or on through that overlay's own action; the
//! list beside it, built in `menus` ([`crate::menus::overlays_list`]), runs the registry's
//! actions as View does.

use apertrust_ui::Translator;
use apertrust_ui::i18n::Args;

use crate::actions::ActionId;

/// Which of the overlays show, or were hidden: each flag one overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub guides: bool,
    pub highlights: bool,
    pub shadows: bool,
    pub gamut: bool,
}

/// The overlays in a fixed order, each its name in a sentence ("guides"), a message id, and
/// the action that turns it on or off.
const OVERLAYS: [(&str, ActionId); 4] = [
    ("overlays-name-guides", ActionId::GUIDES),
    ("overlays-name-highlights", ActionId::CLIPPING_HIGHLIGHTS),
    ("overlays-name-shadows", ActionId::CLIPPING_SHADOWS),
    ("overlays-name-gamut", ActionId::CLIPPING_GAMUT),
];

impl Shown {
    /// Whether any overlay shows.
    pub fn any(self) -> bool {
        self.flags().contains(&true)
    }

    fn flags(self) -> [bool; 4] {
        [self.guides, self.highlights, self.shadows, self.gamut]
    }

    /// The overlays in `self`, each with its name and the action that turns it.
    fn each(self) -> impl Iterator<Item = (&'static str, ActionId)> {
        let flags = self.flags();
        (OVERLAYS.into_iter().zip(flags)).filter_map(|(overlay, on)| on.then_some(overlay))
    }
}

/// What the face's click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// Hide every overlay showing, remembering them.
    Hide(Shown),
    /// Bring back the overlays remembered.
    BringBack(Shown),
    /// Open the list, as the chevron does, so a click never does nothing visible.
    OpenList,
}

/// What a click on the face does with `showing` the overlays showing and `remembered` those
/// the last hide hid: while any shows, it hides them; while none does, it brings back those
/// remembered; with none remembered either, it opens the list.
pub fn click(showing: Shown, remembered: Shown) -> Click {
    if showing.any() {
        Click::Hide(showing)
    } else if remembered.any() {
        Click::BringBack(remembered)
    } else {
        Click::OpenList
    }
}

/// The Overlays button's state: the set the last hide hid, for the app's run and never
/// saved, whether the list is to open as the bar is next drawn, and what screen readers
/// last heard of a hide or a bring-back.
#[derive(Debug, Default)]
pub struct Overlays {
    hidden: Shown,
    open_list: bool,
    said: String,
}

impl Overlays {
    /// The face's click, with `showing` the overlays showing: the actions that turn the
    /// overlays hidden or brought back the other way, each through its own action, to run.
    /// A hide replaces what was remembered by exactly what it hid; a bring-back leaves it.
    pub fn clicked(&mut self, showing: Shown, words: &Translator) -> Vec<ActionId> {
        let (turned, said) = match click(showing, self.hidden) {
            Click::Hide(shown) => {
                self.hidden = shown;
                (shown, "overlays-hidden")
            }
            Click::BringBack(hidden) => (hidden, "overlays-brought-back"),
            Click::OpenList => {
                self.open_list = true;
                return Vec::new();
            }
        };
        self.said = said_of(words, said, turned);
        turned.each().map(|(_, action)| action).collect()
    }

    /// Whether the list is to open as the bar is drawn now; asked once, by a click with
    /// nothing showing and nothing remembered.
    pub fn take_open_list(&mut self) -> bool {
        std::mem::take(&mut self.open_list)
    }

    /// What screen readers heard of the last hide or bring-back, said politely.
    pub fn said(&self) -> &str {
        &self.said
    }
}

/// `message`, "{ $overlays } hidden", naming the overlays in `turned`: "Guides and
/// highlights".
fn said_of(words: &Translator, message: &str, turned: Shown) -> String {
    let names: Vec<String> = turned.each().map(|(name, _)| words.text(name)).collect();
    let list = |id: &str, parts: [&str; 4]| {
        let mut args = Args::new();
        for (name, part) in ["first", "second", "third", "fourth"]
            .into_iter()
            .zip(parts)
        {
            args.set(name, part.to_owned());
        }
        words.text_with(id, Some(&args))
    };
    let joined = match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => list("overlays-and-two", [a, b, "", ""]),
        [a, b, c] => list("overlays-and-three", [a, b, c, ""]),
        // Four overlays at most.
        [a, b, c, d, ..] => list("overlays-and-four", [a, b, c, d]),
    };
    // A sentence starts with a capital.
    let mut chars = joined.chars();
    let first = chars.next().map(|c| c.to_uppercase().collect::<String>());
    let overlays = first.unwrap_or_default() + chars.as_str();
    let mut args = Args::new();
    args.set("overlays", overlays);
    words.text_with(message, Some(&args))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUIDES: Shown = Shown {
        guides: true,
        highlights: false,
        shadows: false,
        gamut: false,
    };
    const BOTH: Shown = Shown {
        guides: false,
        highlights: true,
        shadows: true,
        gamut: false,
    };

    /// Every state of the overlays showing and of the set remembered: any showing is hidden,
    /// whatever is remembered; none showing brings the set back, or opens the list.
    #[test]
    fn the_click_hides_what_shows_else_brings_back_else_opens_the_list() {
        let none = Shown::default();
        for showing in [
            none,
            GUIDES,
            BOTH,
            Shown {
                guides: true,
                ..BOTH
            },
        ] {
            for remembered in [none, GUIDES, BOTH] {
                let click = click(showing, remembered);
                let expected = if showing.any() {
                    Click::Hide(showing)
                } else if remembered.any() {
                    Click::BringBack(remembered)
                } else {
                    Click::OpenList
                };
                assert_eq!(click, expected, "{showing:?} over {remembered:?}");
            }
        }
    }
}
