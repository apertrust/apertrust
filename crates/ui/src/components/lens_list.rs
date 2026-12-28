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

//! The lens list row (`docs/gui.md`, Lens list rows): a choice row whose value is a name,
//! a camera's or a lens's model, and whose list is too long for the row's options, so it is
//! asked for as the row opens and arrives later (decision 171).
//!
//! - **At rest** a Blended choice row ([`super::Choice`]): the label, the kept marker, then
//!   the name the tool holds, or "Not detected" while it holds none. While the name is no
//!   entry of the database the marker is drawn hollow, ○, at rest, the row's tooltip says
//!   so and what to do, and screen readers hear it as the row's description.
//! - **The list** opens under the row from a click, Enter, Space or ↓, and is the popup
//!   service's searchable dropdown ([`crate::popup::Request::searchable`]), drawn on every
//!   platform, the Mac included: a filter line, the matches for the photo under their
//!   heading, a separator, then every maker, each a submenu of its models; typing replaces
//!   them with one flat list of what it matches, "Maker, Model". The arrows move, Enter
//!   chooses, Escape closes with nothing chosen.
//! - **The row asks for the list:** it reports [`LensListAction::Open`] as the list opens,
//!   which shows "Reading lens profiles…" until the caller gives the [`Lists`] it asked
//!   the session for, as the next frames' value of [`LensList::lists`], which the open list
//!   then shows in its place. A caller that answers one list with another, as the list of
//!   the next photo, forgets the first when it asks again.
//! - **A choice** is reported as [`LensListAction::Pick`] with the name to store; a press on
//!   the marker as [`LensListAction::ToggleKeep`].

use std::cell::Cell;

use egui::{Rect, Ui};

use super::{Choice, ChoiceAction, ChoiceStyle, Mark, choice};
use crate::popup::{self, Entry, Item, Request, Search, Submenu};
use crate::translator;

/// One entry of a list: what choosing it stores, and the words its row of the list shows,
/// a model under its maker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// What the control stores, the database's model name.
    pub value: String,
    /// The heading it is listed under; empty for none.
    pub maker: String,
    /// What the list shows: a camera's or a lens's model.
    pub label: String,
}

impl Candidate {
    /// Its words where its maker is not above it, "Maker, Model".
    fn full(&self) -> String {
        if self.maker.is_empty() {
            self.label.clone()
        } else {
            format!("{}, {}", self.maker, self.label)
        }
    }
}

/// The two lists a row asks for, as the session gives them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lists {
    /// The entries that match the photo, as darktable's find buttons list them.
    pub matches: Vec<Candidate>,
    /// Every entry the list offers, in its order, which the list groups by maker.
    pub all: Vec<Candidate>,
}

/// What the user did to the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LensListAction {
    /// The list opened: the caller asks the session for its [`Lists`].
    Open,
    /// An entry was chosen: the name to store, its [`Candidate::value`].
    Pick(String),
    /// The marker was pressed: keep the control, or release it.
    ToggleKeep,
}

/// The lens list row.
pub struct LensList<'a> {
    label: &'a str,
    name: &'a str,
    promise: Option<&'a str>,
    value: &'a str,
    unmatched: Option<&'a str>,
    mark: Mark,
    enabled: bool,
    lists: Option<&'a Lists>,
}

impl<'a> LensList<'a> {
    /// `label` is the short, translated label, `name` the control's full name, unique in its
    /// tool, and `value` the name the control holds, which may be empty.
    pub fn new(label: &'a str, name: &'a str, value: &'a str) -> Self {
        LensList {
            label,
            name,
            promise: None,
            value,
            unmatched: None,
            mark: Mark::None,
            enabled: true,
            lists: None,
        }
    }

    /// The control's promise, in the tooltip.
    pub fn promise(mut self, text: &'a str) -> Self {
        self.promise = Some(text);
        self
    }

    /// The kept marker after the label, as a choice row's.
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }

    /// A disabled row is dimmed and ignores input.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The value is no entry of the database, or none is named: the marker is drawn hollow
    /// at rest, and `why`, translated, says so and what to do, as the row's tooltip in
    /// place of the promise and its description to screen readers.
    pub fn unmatched(mut self, why: &'a str) -> Self {
        self.unmatched = Some(why);
        self
    }

    /// The lists the session gave for the row as it opened, or none yet.
    pub fn lists(mut self, lists: Option<&'a Lists>) -> Self {
        self.lists = lists;
        self
    }

    /// Draws the row, and its list while it is open; what the user did.
    pub fn show(self, ui: &mut Ui) -> Option<LensListAction> {
        let words = translator(ui.ctx());
        let list = choice::list_id(ui, self.name);
        let none = words.text("lens-list-not-detected");
        let shown = if self.value.is_empty() {
            none.as_str()
        } else {
            self.value
        };
        let options = [shown];
        // The list shows its notice first, whatever the caller holds from an earlier one.
        let opened = Cell::new(false);
        let (name, value) = (self.name, self.value);
        let reading = words.text("lens-list-reading");
        let mut row = Choice::new(self.label, &options, 0)
            .name(self.name)
            .style(ChoiceStyle::Blended)
            .mark(self.mark)
            .enabled(self.enabled)
            .hollow(self.unmatched.is_some())
            .list_of(|anchor: Rect| {
                opened.set(true);
                searchable(anchor, name, notice(&reading), &words)
            });
        if let Some(tip) = self.unmatched.or(self.promise) {
            row = row.promise(tip);
        }
        if let Some(why) = self.unmatched {
            row = row.description(why);
        }
        let action = row.show(ui);
        // The list the session gave, in the place of the notice, once and as it arrives.
        let loaded = ui.scope_id().with(("lens list loaded", list));
        if opened.get() {
            ui.data_mut(|d| d.insert_temp(loaded, false));
        } else if let Some(lists) = self.lists
            && popup::is_drawn(ui.ctx(), list)
            && !ui.data(|d| d.get_temp::<bool>(loaded).unwrap_or(true))
        {
            popup::replace(ui.ctx(), list, entries(lists, value, &words));
            ui.data_mut(|d| d.insert_temp(loaded, true));
        }
        match action {
            _ if opened.get() => Some(LensListAction::Open),
            Some(ChoiceAction::ToggleKeep) => Some(LensListAction::ToggleKeep),
            Some(ChoiceAction::Picked(id)) => self
                .lists
                .and_then(|lists| picked(lists, &id))
                .map(|candidate| LensListAction::Pick(candidate.value.clone())),
            // A row with one option and no end items sets, types and quads nothing.
            Some(
                ChoiceAction::Set(_)
                | ChoiceAction::Quad
                | ChoiceAction::End(..)
                | ChoiceAction::Typed(_),
            )
            | None => None,
        }
    }
}

/// The searchable dropdown of `entries` under `anchor` for the row `name`.
fn searchable(anchor: Rect, name: &str, entries: Vec<Entry>, words: &crate::Translator) -> Request {
    let search = Search {
        hint: words.text("lens-list-filter"),
        none: words.text("lens-list-none"),
    };
    Request::searchable(anchor, name, entries, search)
}

/// What the list says while the session has not answered.
fn notice(reading: &str) -> Vec<Entry> {
    vec![Entry::Heading(reading.to_owned())]
}

/// The id of the item of `candidate` among the matches, `index`.
fn matched(index: usize) -> String {
    format!("m{index}")
}

/// The id of the item of the entry `index` of every entry.
fn listed(index: usize) -> String {
    format!("a{index}")
}

/// The entry of `lists` the item `id` stands for.
fn picked<'l>(lists: &'l Lists, id: &str) -> Option<&'l Candidate> {
    let (list, index) = match id.split_at_checked(1)? {
        ("m", index) => (&lists.matches, index),
        ("a", index) => (&lists.all, index),
        _ => return None,
    };
    list.get(index.parse::<usize>().ok()?)
}

/// The list's entries for `lists`, `current` the name the control holds, whose item is
/// checked: the matches for the photo under their heading, a separator where both lists
/// have entries, then a submenu of the entries of each maker, makers in alphabetical
/// order, each maker's entries in the order the list gave.
fn entries(lists: &Lists, current: &str, words: &crate::Translator) -> Vec<Entry> {
    let mut entries = Vec::new();
    if !lists.matches.is_empty() {
        entries.push(Entry::Heading(words.text("lens-list-matches")));
        for (index, candidate) in lists.matches.iter().enumerate() {
            let item = Item::new(matched(index), candidate.full());
            entries.push(item.checked(candidate.value == current).into());
        }
        if !lists.all.is_empty() {
            entries.push(Entry::Separator);
        }
    }
    let mut makers: Vec<(&str, Vec<(usize, &Candidate)>)> = Vec::new();
    for (index, candidate) in lists.all.iter().enumerate() {
        let at = makers
            .iter()
            .position(|(maker, _)| *maker == candidate.maker);
        match at {
            Some(at) => makers[at].1.push((index, candidate)),
            None => makers.push((candidate.maker.as_str(), vec![(index, candidate)])),
        }
    }
    makers.sort_by_cached_key(|(maker, _)| maker.to_lowercase());
    for (at, (maker, members)) in makers.into_iter().enumerate() {
        let items = members
            .into_iter()
            .map(|(index, candidate)| {
                let item = Item::new(listed(index), candidate.label.as_str());
                item.checked(candidate.value == current).into()
            })
            .collect();
        entries.push(Submenu::new(format!("maker{at}"), maker, items).into());
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(maker: &str, label: &str) -> Candidate {
        Candidate {
            value: label.to_owned(),
            maker: maker.to_owned(),
            label: label.to_owned(),
        }
    }

    #[test]
    fn an_entry_is_found_as_the_item_that_stands_for_it() {
        let lists = Lists {
            matches: vec![candidate("Fujifilm", "XF18mmF2 R")],
            all: vec![
                candidate("Canon", "EF 50mm f/1.8"),
                candidate("Fujifilm", "XF18mmF2 R"),
            ],
        };
        assert_eq!(
            picked(&lists, "m0").map(|c| c.label.as_str()),
            Some("XF18mmF2 R")
        );
        assert_eq!(
            picked(&lists, "a0").map(|c| c.label.as_str()),
            Some("EF 50mm f/1.8")
        );
        assert_eq!(picked(&lists, "a2"), None);
        assert_eq!(picked(&lists, "m1"), None);
        assert_eq!(picked(&lists, "x0"), None);
        assert_eq!(picked(&lists, "a"), None);
        assert_eq!(picked(&lists, ""), None);
    }

    #[test]
    fn a_candidate_names_its_maker_before_its_model() {
        assert_eq!(candidate("Fujifilm", "X-T3").full(), "Fujifilm, X-T3");
        assert_eq!(candidate("", "X-T3").full(), "X-T3");
    }
}
