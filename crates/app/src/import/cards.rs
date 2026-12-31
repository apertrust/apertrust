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
//! Settings › Import's When a card is connected ([`CardConnected`]) leaves the cards
//! unwatched, so never marked, or opens Import by itself for a card newly in
//! ([`Cards::take_came`], [`opens`]).

use std::path::PathBuf;

use apertrust_base::settings::Choice;
use apertrust_engine::session::library::Trees;
use apertrust_engine::session::{Command, LibraryCommand, LibraryEvent};
use apertrust_library::import::imported;
use apertrust_ui::i18n::{Args, Translator};
use eframe::egui;

/// What the app does as a card comes in, `import.card_connected`, Settings › Import's When
/// a card is connected (decision 85).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardConnected {
    /// Do nothing: the cards are not watched, and Import… is never marked.
    Nothing,
    /// Mark Import, the default: the dot on Import… while a card with new photos is in.
    #[default]
    Mark,
    /// Open Import: Import opens by itself with a card newly in chosen, where it can, the
    /// card marked as with Mark Import.
    Open,
}

/// When a card is connected's options as settings keep them.
impl Choice for CardConnected {
    const OPTIONS: &'static [(CardConnected, &'static str)] = &[
        (CardConnected::Nothing, "nothing"),
        (CardConnected::Mark, "mark"),
        (CardConnected::Open, "open"),
    ];
}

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
    /// The first card newly in with new photos since [`Cards::take_came`] last took it, by
    /// its mount point.
    came: Option<PathBuf>,
}

impl Cards {
    /// Takes in `event` where it is a card's: `CardIn` adds the card or tells its count
    /// anew, in its place, `CardOut` takes it out. A card not held before, with new photos,
    /// has come in; one held already, told again after a new watch or an import, has not.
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
                    None => {
                        if *new > 0 && self.came.is_none() {
                            self.came = Some(mount_point.clone());
                        }
                        self.cards.push(card);
                    }
                }
            }
            LibraryEvent::CardOut { mount_point } => {
                self.cards.retain(|card| card.mount_point != *mount_point);
                if self.came.as_ref() == Some(mount_point) {
                    self.came = None;
                }
            }
            _ => {}
        }
    }

    /// The card come in with new photos since the last call, by its mount point, the first
    /// where several have: the one Open Import opens Import for.
    /// A card whose count fell to none since is not one.
    pub fn take_came(&mut self) -> Option<PathBuf> {
        let cards = &self.cards;
        let new = |point: &PathBuf| cards.iter().any(|c| c.mount_point == *point && c.new > 0);
        self.came.take().filter(new)
    }

    /// The card Import… is marked for: the first in with new photos, none where every card
    /// in holds only photos imported before.
    pub fn marked(&self) -> Option<&Card> {
        self.cards.iter().find(|card| card.new > 0)
    }
}

/// What the session is sent to watch the cards against `trees`, the trees Import's check
/// walks, as `chosen` says: `WatchCards` where the trees they resolve to by name
/// ([`imported::trees_by_name`]) differ from those `watched` last sent for, as at the start
/// or as watching starts again, or where `again`, an import having ended, so every card in
/// is counted anew; else nothing, a folder opened whose trees resolve the same included, one
/// inside the default folder's tree among them. The trees by name are told from their text
/// alone, so this call, made on the interface's thread each frame, never waits on a share
/// that hangs. With Do nothing chosen, never `WatchCards`, and `StopWatchingCards` once
/// where a watch was sent.
pub fn watch(
    watched: &mut Option<Vec<PathBuf>>,
    trees: Trees,
    again: bool,
    chosen: CardConnected,
) -> Option<Command> {
    if chosen == CardConnected::Nothing {
        let stop = Command::Library(LibraryCommand::StopWatchingCards);
        return watched.take().map(|_| stop);
    }
    let folders = imported::trees_by_name(&trees.base_folder, &trees.default_folder, &trees.places);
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

/// The card Import opens by itself for, as `chosen` says: `came`, a card newly in with new
/// photos, where Open Import is chosen and Import is `free` to open (Import… can run and no
/// dialog is up); none otherwise, the card then only marked.
pub fn opens(chosen: CardConnected, came: Option<PathBuf>, free: bool) -> Option<PathBuf> {
    came.filter(|_| chosen == CardConnected::Open && free)
}

/// The card's polite live region at `at`, taking no room: screen readers hear `said`, the
/// marked card's words, once, as the dot appears; empty while none is.
pub fn said_region(ui: &egui::Ui, at: egui::Pos2, said: &str) {
    apertrust_ui::components::announce(ui, egui::Id::unique("apertrust card said"), at, said);
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use apertrust_engine::session::library::Places;
    use apertrust_ui::Locale;

    use super::*;
    use crate::export::folder::{WINDOWS, as_pattern};
    use crate::testing::paths::rooted;

    const MARK: CardConnected = CardConnected::Mark;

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
        // Folders as the app writes them: absolute, and as a pattern reads them back.
        let text = |path: &str| as_pattern(&rooted(path), WINDOWS);
        let photos = text("/photos");
        let trees = |base: &str, open: Option<&Path>| Trees {
            base_folder: base.to_owned(),
            default_folder: text("/photos/Apertrust"),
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
        let (day, trip) = (&rooted("/photos/2026-11"), &rooted("/trips/Lisbon"));
        let start = trees("$(FOLDER.OPEN)", Some(day));
        let first = sent(watch(&mut watched, start.clone(), false, MARK));
        assert_eq!(
            first,
            Some(("$(FOLDER.OPEN)".to_owned(), Some(day.to_owned())))
        );
        assert_eq!(sent(watch(&mut watched, start.clone(), false, MARK)), None);
        // An import ended: the same trees again, so the counts follow.
        let again = sent(watch(&mut watched, start, true, MARK));
        assert!(again.is_some());
        // Another folder open, which `$(FOLDER.OPEN)` expands to.
        let opened = sent(watch(
            &mut watched,
            trees("$(FOLDER.OPEN)", Some(trip)),
            false,
            MARK,
        ));
        assert_eq!(
            opened,
            Some(("$(FOLDER.OPEN)".to_owned(), Some(trip.to_owned())))
        );
        // Folder a folder of its own: the folder open no longer counts.
        let changed = sent(watch(&mut watched, trees(&photos, Some(trip)), false, MARK));
        assert_eq!(changed, Some((photos.clone(), Some(trip.to_owned()))));
        assert_eq!(
            sent(watch(&mut watched, trees(&photos, Some(day)), false, MARK)),
            None
        );
        assert_eq!(watched, Some(vec![rooted("/photos")]));
        // A folder opened inside the default folder's tree: the trees are that tree alone,
        // so another folder opened inside it sends nothing.
        let inside = |at: &str| trees("$(FOLDER.OPEN)", Some(&rooted(at)));
        let entered = sent(watch(
            &mut watched,
            inside("/photos/Apertrust/A"),
            false,
            MARK,
        ));
        assert!(entered.is_some());
        let next = sent(watch(
            &mut watched,
            inside("/photos/Apertrust/B"),
            false,
            MARK,
        ));
        assert_eq!(next, None);
    }

    /// Do nothing sends no `WatchCards`, from the start or as the trees change, and
    /// `StopWatchingCards` once where a watch was sent; another choice then watches again,
    /// Open Import as Mark Import does.
    #[test]
    fn do_nothing_never_watches_and_stops_a_watch_once() {
        let trees = || Trees {
            base_folder: "/photos".to_owned(),
            default_folder: "/photos/Apertrust".to_owned(),
            places: Places::default(),
        };
        let sent = |command: Option<Command>| match command {
            Some(Command::Library(LibraryCommand::WatchCards { .. })) => "watch",
            Some(Command::Library(LibraryCommand::StopWatchingCards)) => "stop",
            None => "nothing",
            Some(other) => panic!("{other:?}"),
        };
        let nothing = CardConnected::Nothing;
        let mut watched = None;
        // Chosen at the start: never watched, an import ending included.
        assert_eq!(
            sent(watch(&mut watched, trees(), false, nothing)),
            "nothing"
        );
        assert_eq!(sent(watch(&mut watched, trees(), true, nothing)), "nothing");
        // Mark Import, then Do nothing: one stop, then nothing more.
        assert_eq!(sent(watch(&mut watched, trees(), false, MARK)), "watch");
        assert_eq!(sent(watch(&mut watched, trees(), false, nothing)), "stop");
        assert_eq!(watched, None);
        assert_eq!(
            sent(watch(&mut watched, trees(), false, nothing)),
            "nothing"
        );
        assert_eq!(sent(watch(&mut watched, trees(), true, nothing)), "nothing");
        // Open Import watches again, the same trees as before.
        let open = CardConnected::Open;
        assert_eq!(sent(watch(&mut watched, trees(), false, open)), "watch");
        assert_eq!(sent(watch(&mut watched, trees(), false, open)), "nothing");
        assert_eq!(sent(watch(&mut watched, trees(), false, MARK)), "nothing");
    }

    /// A card has come in where `CardIn` tells one not held, with new photos, once: never
    /// as a held card is told again, after a new watch or an import, even where its new
    /// photos rise from none; the first of two come in a frame is the one, and one out, or
    /// counted to none, before it was taken has not come. In again after `CardOut`, it has.
    #[test]
    fn a_card_comes_in_once_not_as_a_held_card_is_counted_again() {
        let mut cards = Cards::default();
        assert_eq!(cards.take_came(), None);
        cards.apply(&card_in("/Volumes/EOS_DIGITAL", "EOS_DIGITAL", 214));
        let eos = Some(PathBuf::from("/Volumes/EOS_DIGITAL"));
        assert_eq!(cards.take_came(), eos);
        assert_eq!(cards.take_came(), None);
        // Counted again, by a new watch or after an import.
        cards.apply(&card_in("/Volumes/EOS_DIGITAL", "EOS_DIGITAL", 214));
        cards.apply(&card_in("/Volumes/EOS_DIGITAL", "EOS_DIGITAL", 3));
        assert_eq!(cards.take_came(), None);
        // One with no new photos has not come in, nor has it once a recount finds some.
        cards.apply(&card_in("/Volumes/LUMIX", "LUMIX", 0));
        cards.apply(&card_in("/Volumes/LUMIX", "LUMIX", 7));
        assert_eq!(cards.take_came(), None);
        // Two in one frame: the first.
        cards.apply(&card_in("/Volumes/NIKON", "NIKON", 3));
        cards.apply(&card_in("/Volumes/CANON", "CANON", 9));
        assert_eq!(cards.take_came(), Some(PathBuf::from("/Volumes/NIKON")));
        // In and out before it was taken.
        cards.apply(&card_in("/Volumes/SONY", "SONY", 4));
        cards.apply(&card_out("/Volumes/SONY"));
        assert_eq!(cards.take_came(), None);
        // Counted to none before it was taken.
        cards.apply(&card_in("/Volumes/FUJI", "FUJI", 5));
        cards.apply(&card_in("/Volumes/FUJI", "FUJI", 0));
        assert_eq!(cards.take_came(), None);
        // Out, then in again.
        cards.apply(&card_out("/Volumes/EOS_DIGITAL"));
        cards.apply(&card_in("/Volumes/EOS_DIGITAL", "EOS_DIGITAL", 214));
        assert_eq!(cards.take_came(), eos);
    }

    /// When a card is connected's row in every language: its label, its options by their
    /// ids, and its help, which names each option as the list does.
    #[test]
    fn when_a_card_is_connected_has_its_words_in_every_language() {
        let cases = [
            (
                Locale::EnGb,
                "When a card is connected",
                ["Do nothing", "Mark Import", "Open Import"],
            ),
            (
                Locale::EnUs,
                "When a card is connected",
                ["Do nothing", "Mark Import", "Open Import"],
            ),
            (
                Locale::Uk,
                "Коли під’єднано картку",
                ["Нічого не робити", "Позначати Імпорт", "Відкривати Імпорт"],
            ),
            (
                Locale::Pl,
                "Po podłączeniu karty",
                ["Nic nie rób", "Oznaczaj Import", "Otwieraj Import"],
            ),
        ];
        let id = "setting-import-card-connected";
        for (locale, label, options) in cases {
            let words = Translator::new(locale);
            assert_eq!(words.text(&format!("{id}-label")), label, "{locale:?}");
            let help = words.text(&format!("{id}-help"));
            for ((_, option), expected) in CardConnected::OPTIONS.iter().zip(options) {
                let said = words.text(&format!("{id}-option-{option}"));
                assert_eq!(said, expected, "{locale:?} {option}");
                assert!(help.contains(&format!("{expected}:")), "{locale:?} {help}");
            }
        }
    }

    /// Import opens by itself only with Open Import chosen, for a card come in, where it is
    /// free to open; else nothing, the card only marked.
    #[test]
    fn import_opens_by_itself_only_for_open_import_and_where_it_can() {
        let eos = || Some(PathBuf::from("/Volumes/EOS_DIGITAL"));
        let cases = [
            (CardConnected::Open, eos(), true, eos()),
            (CardConnected::Open, eos(), false, None),
            (CardConnected::Open, None, true, None),
            (CardConnected::Mark, eos(), true, None),
            (CardConnected::Nothing, eos(), true, None),
        ];
        for (chosen, came, free, expected) in cases {
            assert_eq!(opens(chosen, came, free), expected, "{chosen:?} {free}");
        }
    }
}
