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

//! A card coming in (decision 85, step 20c; `docs/gui.md`, The Toolbar): the app watches
//! the cards from its start, `WatchCards` with the trees Import's check walks, the same
//! values its sheet sends, and again as the folders they resolve to change and after an
//! import ends, so each card's count follows ([`watch`]). The cards the session tells in
//! and out are mirrored ([`Cards`]), a new watch's count replacing a card's in place, and
//! one taken out between two watches told out by the session; while one with new photos is
//! in, the Toolbar's Import… and Collections' carry a dot, its words "EOS_DIGITAL: 214 new photos" ([`Card::words`]) their tooltip and
//! description, said once, politely ([`said_region`]), and Import opens with it chosen.

use std::path::PathBuf;

use apertrust_engine::session::library::Trees;
use apertrust_engine::session::{Command, LibraryCommand, LibraryEvent};
use apertrust_library::imported;
use apertrust_ui::i18n::{Args, Translator};
use eframe::egui;

/// A card in, as the session's watch told it: its mount point, its volume's name and its
/// photos not imported before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub mount_point: PathBuf,
    pub name: String,
    pub new: usize,
}

impl Card {
    /// What Import… says of it: "EOS_DIGITAL: 214 new photos".
    pub fn words(&self, words: &Translator) -> String {
        let mut args = Args::new();
        args.set("name", self.name.clone());
        args.set("count", self.new as f64);
        words.text_with("import-card-new", Some(&args))
    }
}

/// The cards in, in the order they came, as `CardIn` and `CardOut` tell them.
#[derive(Debug, Default)]
pub struct Cards {
    cards: Vec<Card>,
}

impl Cards {
    /// Takes in `event` where it is a card's: `CardIn` adds the card or tells its count
    /// anew, in its place, `CardOut` takes it out.
    pub fn apply(&mut self, event: &LibraryEvent) {
        match event {
            LibraryEvent::CardIn {
                mount_point,
                name,
                new,
            } => {
                let card = Card {
                    mount_point: mount_point.clone(),
                    name: name.clone(),
                    new: *new,
                };
                match (self.cards.iter_mut()).find(|card| card.mount_point == *mount_point) {
                    Some(kept) => *kept = card,
                    None => self.cards.push(card),
                }
            }
            LibraryEvent::CardOut { mount_point } => {
                self.cards.retain(|card| card.mount_point != *mount_point);
            }
            _ => {}
        }
    }

    /// The card Import… is marked for: the first in with new photos, none where every card
    /// in holds only photos imported before.
    pub fn marked(&self) -> Option<&Card> {
        self.cards.iter().find(|card| card.new > 0)
    }
}

/// What the session is sent to watch the cards against `trees`, the trees Import's check
/// walks: `WatchCards` where the folders they resolve to differ from those `watched` last
/// sent for, as at the start, or where `again`, an import having ended, so every card in
/// is counted anew; else nothing, a folder opened whose trees resolve the same included.
pub fn watch(watched: &mut Option<Vec<PathBuf>>, trees: Trees, again: bool) -> Option<Command> {
    let folders = imported::trees(&trees.base_folder, &trees.default_folder, &trees.places);
    if !again && watched.as_ref() == Some(&folders) {
        return None;
    }
    *watched = Some(folders);
    let Trees {
        base_folder,
        default_folder,
        places,
    } = trees;
    Some(Command::Library(LibraryCommand::WatchCards {
        base_folder,
        default_folder,
        places,
    }))
}

/// The card's polite live region at `at`, taking no room: screen readers hear `said`, the
/// marked card's words, once, as the dot appears; empty while none is.
pub fn said_region(ui: &egui::Ui, at: egui::Pos2, said: &str) {
    let at = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
    let response = ui.interact(
        at,
        egui::Id::unique("apertrust card said"),
        egui::Sense::hover(),
    );
    let role = egui::accesskit::Role::Status;
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, said));
    (ui.ctx()).accesskit_node_builder(response.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use apertrust_engine::session::library::Places;
    use apertrust_ui::Locale;

    use super::*;

    fn card_in(at: &str, name: &str, new: usize) -> LibraryEvent {
        LibraryEvent::CardIn {
            mount_point: PathBuf::from(at),
            name: name.to_owned(),
            new,
        }
    }

    fn card_out(at: &str) -> LibraryEvent {
        LibraryEvent::CardOut {
            mount_point: PathBuf::from(at),
        }
    }

    /// The mark is the first card in with new photos; a count told anew keeps its place,
    /// none new unmarks it, and `CardOut` takes it out, the next card with new photos then
    /// marked. Another library event changes nothing.
    #[test]
    fn the_mark_follows_the_cards_in_and_out() {
        let mut cards = Cards::default();
        assert_eq!(cards.marked(), None);
        cards.apply(&card_in("/Volumes/EOS_DIGITAL", "EOS_DIGITAL", 214));
        let marked = |cards: &Cards| cards.marked().map(|card| (card.name.clone(), card.new));
        assert_eq!(marked(&cards), Some(("EOS_DIGITAL".to_owned(), 214)));
        cards.apply(&card_in("/Volumes/NIKON", "NIKON", 3));
        assert_eq!(marked(&cards), Some(("EOS_DIGITAL".to_owned(), 214)));
        // Every photo on it imported now: the next card is marked.
        cards.apply(&card_in("/Volumes/EOS_DIGITAL", "EOS_DIGITAL", 0));
        assert_eq!(marked(&cards), Some(("NIKON".to_owned(), 3)));
        cards.apply(&card_in("/Volumes/EOS_DIGITAL", "EOS_DIGITAL", 5));
        assert_eq!(marked(&cards), Some(("EOS_DIGITAL".to_owned(), 5)));
        cards.apply(&card_out("/Volumes/EOS_DIGITAL"));
        assert_eq!(marked(&cards), Some(("NIKON".to_owned(), 3)));
        cards.apply(&card_out("/Volumes/NIKON"));
        assert_eq!(cards.marked(), None);
        // A card out that was never in, and another event, change nothing.
        cards.apply(&card_in("/Volumes/NIKON", "NIKON", 3));
        cards.apply(&card_out("/Volumes/OTHER"));
        cards.apply(&LibraryEvent::Volumes {
            volumes: Vec::new(),
        });
        assert_eq!(marked(&cards), Some(("NIKON".to_owned(), 3)));
    }

    /// The words, plural-aware in every language.
    #[test]
    fn the_words_name_the_card_and_its_new_photos() {
        let card = |new| Card {
            mount_point: PathBuf::from("/Volumes/EOS_DIGITAL"),
            name: "EOS_DIGITAL".to_owned(),
            new,
        };
        let cases = [
            (Locale::EnGb, 214, "EOS_DIGITAL: 214 new photos"),
            (Locale::EnGb, 1, "EOS_DIGITAL: 1 new photo"),
            (Locale::EnUs, 2, "EOS_DIGITAL: 2 new photos"),
            (Locale::Uk, 1, "EOS_DIGITAL: 1 новий знімок"),
            (Locale::Uk, 3, "EOS_DIGITAL: 3 нові знімки"),
            (Locale::Uk, 5, "EOS_DIGITAL: 5 нових знімків"),
            // Polish's one and few forms are left out: the spelling check takes their
            // adjective for an English word misspelled.
            (Locale::Pl, 214, "EOS_DIGITAL: 214 nowych zdjęć"),
            (Locale::Pl, 5, "EOS_DIGITAL: 5 nowych zdjęć"),
        ];
        for (locale, new, expected) in cases {
            let words = Translator::new(locale);
            assert_eq!(card(new).words(&words), expected, "{locale:?} {new}");
        }
    }

    /// `WatchCards` goes at the start, with the trees as Import's check walks them, then
    /// only as the folders they resolve to change, or after an import ends with them the
    /// same: a folder opened that Folder's pattern does not name sends nothing.
    #[test]
    fn the_cards_are_watched_from_the_start_and_again_as_the_trees_change() {
        let trees = |base: &str, open: Option<&Path>| Trees {
            base_folder: base.to_owned(),
            default_folder: "/photos/Apertrust".to_owned(),
            places: Places {
                open_folder: open.map(Path::to_owned),
                ..Places::default()
            },
        };
        let sent = |command: Option<Command>| match command {
            Some(Command::Library(LibraryCommand::WatchCards {
                base_folder,
                places,
                ..
            })) => Some((base_folder, places.open_folder)),
            None => None,
            Some(other) => panic!("{other:?}"),
        };
        let mut watched = None;
        let (day, trip) = (Path::new("/photos/2026-11"), Path::new("/trips/Lisbon"));
        let start = trees("$(FOLDER.OPEN)", Some(day));
        let first = sent(watch(&mut watched, start.clone(), false));
        assert_eq!(
            first,
            Some(("$(FOLDER.OPEN)".to_owned(), Some(day.to_owned())))
        );
        assert_eq!(sent(watch(&mut watched, start.clone(), false)), None);
        // An import ended: the same trees again, so the counts follow.
        let again = sent(watch(&mut watched, start, true));
        assert!(again.is_some());
        // Another folder open, which `$(FOLDER.OPEN)` expands to.
        let opened = sent(watch(
            &mut watched,
            trees("$(FOLDER.OPEN)", Some(trip)),
            false,
        ));
        assert_eq!(
            opened,
            Some(("$(FOLDER.OPEN)".to_owned(), Some(trip.to_owned())))
        );
        // Folder a folder of its own: the folder open no longer counts.
        let changed = sent(watch(&mut watched, trees("/photos", Some(trip)), false));
        assert_eq!(changed, Some(("/photos".to_owned(), Some(trip.to_owned()))));
        assert_eq!(
            sent(watch(&mut watched, trees("/photos", Some(day)), false)),
            None
        );
        assert_eq!(watched, Some(vec![PathBuf::from("/photos")]));
    }
}
