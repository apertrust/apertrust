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

//! A searchable dropdown's keys and its flat list ([`Request::searchable`]), the lens list's
//! (`docs/gui.md`, Popups): with nothing typed it is a menu of items and submenus, drawn
//! as a dropdown; typed text replaces it with the flat list of every item it matches,
//! across the submenus, which Enter chooses from and the arrows move through.
//!
//! [`Request::searchable`]: crate::popup::Request::searchable

use egui::{Event, Key};

use super::{Closing, Open, menu_event, step};
use crate::access_key::words;
use crate::popup::{Answer, Entry, Item, filter};

/// The line a searchable dropdown opens on: the checked item at its top, else the first
/// line a key or the pointer reaches, an item or a submenu.
pub(super) fn start(top: &[Entry]) -> Option<usize> {
    (top.iter())
        .position(|entry| matches!(entry, Entry::Item(item) if item.checked == Some(true)))
        .or_else(|| step(top, None, 1))
}

/// The items of `entries` and of every submenu in them that `typed` matches, as one flat
/// list in the order they are drawn: each is the submenu's words, a comma and its own
/// ("Fujifilm, XF16mmF1.4 R WR"), the words it is found by, keeping its id, its check and
/// its tip. An item at the top, which is listed again in a submenu, is listed once, as
/// the first. With no match, one heading saying `none`.
pub(super) fn flat(entries: &[Entry], typed: &str, none: &str) -> Vec<Entry> {
    fn collect(entries: &[Entry], prefix: &str, typed: &str, found: &mut Vec<Item>) {
        for entry in entries {
            match entry {
                Entry::Item(item) => {
                    let text = if prefix.is_empty() {
                        item.text.clone()
                    } else {
                        format!("{prefix}, {}", item.text)
                    };
                    let listed = found.iter().any(|listed| listed.text == text);
                    if !listed && filter::find(&text, typed).is_some() {
                        found.push(Item {
                            text,
                            indent: 0,
                            ..item.clone()
                        });
                    }
                }
                Entry::Submenu(submenu) => {
                    let shown = words(&submenu.text).0;
                    let prefix = if prefix.is_empty() {
                        shown
                    } else {
                        format!("{prefix}, {shown}")
                    };
                    collect(&submenu.entries, &prefix, typed, found);
                }
                Entry::Separator | Entry::Heading(_) | Entry::Group(_) => {}
            }
        }
    }
    let mut found = Vec::new();
    collect(entries, "", typed, &mut found);
    if found.is_empty() {
        vec![Entry::Heading(none.to_owned())]
    } else {
        found.into_iter().map(Entry::Item).collect()
    }
}

/// What `events` do to a searchable dropdown: text typed searches it, Backspace takes a
/// character back, and the rest is a menu's while nothing is typed and the flat list's
/// once something is: the arrows move among the matches, Enter chooses the highlighted
/// one, Escape and Tab close it.
pub(super) fn keys(open: &mut Open, events: Vec<Event>) -> Option<Closing> {
    for event in events {
        let closing = match event {
            Event::Text(text) => {
                typed(open, &text);
                None
            }
            Event::Key {
                key: Key::Backspace | Key::Delete,
                ..
            } => {
                if open.filter.pop().is_some() {
                    refresh(open);
                }
                None
            }
            // A held key opening the list must not choose from it.
            Event::Key {
                key: Key::Enter | Key::Space,
                repeat: true,
                ..
            } => None,
            event if open.flat.is_some() => matches(open, &event),
            event => menu_event(open, event),
        };
        if closing.is_some() {
            return closing;
        }
    }
    None
}

/// Adds `text`, but for control characters and a space before any, which starts nothing,
/// to what is typed; every other character is kept, whether it matches or not.
fn typed(open: &mut Open, text: &str) {
    let before = open.filter.len();
    for c in text.chars().filter(|c| !c.is_control()) {
        if c == ' ' && open.filter.is_empty() {
            continue;
        }
        open.filter.push(c);
    }
    if open.filter.len() != before {
        refresh(open);
    }
}

/// Shows what is typed: the flat list of its matches with the first highlighted, or, with
/// nothing typed, the entries again, on their first line.
fn refresh(open: &mut Open) {
    if open.filter.is_empty() {
        open.flat = None;
        open.path = vec![start(&open.request.entries)];
    } else {
        let none = open
            .request
            .search
            .as_ref()
            .map(|search| search.none.as_str());
        let flat = flat(
            &open.request.entries,
            &open.filter,
            none.unwrap_or_default(),
        );
        open.path = vec![step(&flat, None, 1)];
        open.flat = Some(flat);
    }
}

/// What `event` does to the flat list of the matches.
fn matches(open: &mut Open, event: &Event) -> Option<Closing> {
    let Event::Key { key, modifiers, .. } = event else {
        return None;
    };
    let list = open.flat.as_deref().unwrap_or_default();
    match key {
        Key::ArrowDown | Key::ArrowUp => {
            let by = if *key == Key::ArrowDown { 1 } else { -1 };
            open.path[0] = step(list, open.path[0], by).or(open.path[0]);
        }
        Key::Enter => {
            return match open.path[0].and_then(|at| list.get(at)) {
                Some(Entry::Item(item)) if item.held(modifiers.alt).enabled => {
                    Some((Answer::Chosen(item.held(modifiers.alt).id.clone()), true))
                }
                _ => None,
            };
        }
        Key::Escape | Key::Tab => return Some((Answer::Dismissed, true)),
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use crate::popup::Submenu;

    use super::*;

    fn entries() -> Vec<Entry> {
        let lenses = |ids: &[(&str, &str)]| {
            ids.iter()
                .map(|(id, text)| Item::new(*id, *text).into())
                .collect()
        };
        vec![
            Entry::Heading("Matches".to_owned()),
            Item::new("m0", "Fujifilm, XF16-55mmF2.8 R LM WR")
                .checked(true)
                .into(),
            Entry::Separator,
            Submenu::new(
                "fujifilm",
                "Fujifilm",
                lenses(&[
                    ("0.0", "XF16mmF1.4 R WR"),
                    ("0.1", "XF16-55mmF2.8 R LM WR"),
                    ("0.2", "XF18mmF2 R"),
                ]),
            )
            .into(),
            Submenu::new("laowa", "Laowa", lenses(&[("1.0", "10-18mm f/4.5-5.6")])).into(),
        ]
    }

    fn ids(entries: &[Entry]) -> Vec<&str> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item(item) => Some(item.id.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_flat_list_holds_every_item_that_matches_across_the_submenus() {
        let found = flat(&entries(), "16", "none");
        // The match at the top comes first and is not listed again by its submenu.
        assert_eq!(ids(&found), ["m0", "0.0"]);
        let texts: Vec<&str> = found
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item(item) => Some(item.text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            texts,
            [
                "Fujifilm, XF16-55mmF2.8 R LM WR",
                "Fujifilm, XF16mmF1.4 R WR"
            ]
        );
    }

    #[test]
    fn an_item_is_found_by_its_makers_words_and_whatever_the_case() {
        let found = flat(&entries(), "LAOWA, 10", "none");
        assert_eq!(ids(&found), ["1.0"]);
    }

    #[test]
    fn an_item_keeps_its_check_so_the_chosen_one_stays_marked() {
        let found = flat(&entries(), "16-55", "none");
        let Some(Entry::Item(item)) = found.first() else {
            panic!("{found:?}");
        };
        assert_eq!(item.checked, Some(true));
    }

    #[test]
    fn no_match_is_one_heading_that_says_so() {
        assert_eq!(
            flat(&entries(), "zzz", "No lens matches"),
            [Entry::Heading("No lens matches".to_owned())]
        );
    }

    #[test]
    fn it_starts_on_the_checked_item_else_the_first_line_that_can_be_reached() {
        assert_eq!(start(&entries()), Some(1));
        let mut unchecked = entries();
        unchecked.remove(1);
        // The heading is skipped, the separator is skipped: the first submenu.
        assert_eq!(start(&unchecked), Some(2));
    }
}
