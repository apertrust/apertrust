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

//! More and Less in the Tools panel (decision 152; `docs/gui.md`, Main controls first): what
//! a tool shows while its workspace shows main controls first, and the words of the line at
//! its foot and of ⋯'s Show All Controls.
//!
//! [`More`] is what the tool's page is drawn from: `apertrust-tools`' [`MainControls`] for
//! the tool's values on the photo, and whether the person has opened More, which is the same
//! state as Show All Controls. It decides which rows and tabs show, so More adds exactly the
//! lines it counts; a tool shown whole, because its workspace shows every control or it hides
//! nothing, has none. Whether More is open is the app's, kept as a collapsible group's open
//! state is, per tool and for every workspace, under [`OPEN`], never in the edit or the
//! workspace.

use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_plugin::ImageContext;
use apertrust_tools::main_controls::MainControls;
use apertrust_tools::{Controls, ProcessingTool, Row};
use apertrust_ui::Translator;
use apertrust_ui::i18n::Args;
use apertrust_ui::popup;

/// The id More's open state is kept under, among a tool's groups': the words of ⋯'s item,
/// which no group is named.
pub const OPEN: &str = "show_all_controls";

/// The id of Show All Controls in ⋯, which a processing tool's ⋯ holds beside its
/// editing items while More has something to show.
pub const MENU_ID: &str = "show-all-controls";

/// What a tool shows first, and whether More is open: the tool's page is drawn from it.
#[derive(Debug, Clone)]
pub struct More {
    main: MainControls,
    open: bool,
}

impl More {
    /// What `tool` shows first for `values` on the photo `image`, its defaults for the photo
    /// `defaults` as the session reports them, More `open` as the app keeps it: none where
    /// the tool is shown whole, with no More line and no Show All Controls (rule 2). The
    /// tool's code runs on the UI thread, so one that panics is shown whole.
    pub fn of(
        tool: &dyn ProcessingTool,
        (values, defaults): (&Controls, &Controls),
        image: &ImageContext,
        open: bool,
    ) -> Option<More> {
        let main = catch_unwind(AssertUnwindSafe(|| {
            MainControls::of(tool, values, defaults, image)
        }))
        .ok()?;
        (main.more() > 0).then_some(More { main, open })
    }

    /// Whether More is open, the rest of the tool's rows shown in their places.
    pub fn open(&self) -> bool {
        self.open
    }

    /// More (n)'s n: the lines it adds.
    pub fn count(&self) -> usize {
        self.main.more()
    }

    /// How many controls behind More are off their defaults, said only while it is closed.
    pub fn changed(&self) -> usize {
        self.main.changed()
    }

    /// Whether `row`, the tool's own, shows: by main controls while More is closed, with
    /// the rest as well once it is open, but for a row not built or hidden for the photo.
    pub fn shows(&self, row: &Row) -> bool {
        if self.open {
            self.main.shows_with_more(row)
        } else {
            self.main.shows(row)
        }
    }

    /// Whether the tab `tab`, counted among those the tool shows for its values, is drawn.
    pub fn shows_tab(&self, tab: usize) -> bool {
        if self.open {
            self.main.shows_tab_with_more(tab)
        } else {
            self.main.shows_tab(tab)
        }
    }

    /// Whether the group `group` of `tool` is behind More, which is closed: what a warning
    /// that sends the person to the group says to open first (the Tone Equalizer's, for
    /// Zones).
    pub fn behind(&self, tool: &dyn ProcessingTool, group: &str) -> bool {
        !self.open
            && (tool.definition().rows())
                .find(|row| matches!(row, Row::Group(found) if found.id == group))
                .is_some_and(|row| !self.main.shows(row))
    }

    /// The words of the line and of ⋯'s item, in `words`' language.
    pub fn words(&self, words: &Translator) -> Words {
        Words::of(words, self.count(), self.changed(), self.open)
    }

    /// Show All Controls, ⋯'s item, checked while More is open.
    pub fn menu_item(&self, words: &Translator) -> popup::Entry {
        let text = words.text("menu-show-all-controls");
        popup::Item::new(MENU_ID, text).checked(self.open).into()
    }
}

/// What the More line says: its words, the changed rows' after them while More is closed,
/// and its name to screen readers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// "More (5)" while closed, "Less" while open.
    pub line: String,
    /// "· 2 changed" where hidden rows are off their defaults and More is closed.
    pub changed: Option<String>,
    /// "More, 5 hidden, 2 changed" or "More, 5 hidden", and "Less".
    pub name: String,
}

impl Words {
    /// The words of a line with `count` lines behind it, `changed` controls among them off
    /// their defaults, `open` or not (decision 152, rule 4).
    pub fn of(words: &Translator, count: usize, changed: usize, open: bool) -> Words {
        if open {
            let less = words.text("more-line-less");
            return Words {
                line: less.clone(),
                changed: None,
                name: less,
            };
        }
        let mut args = Args::new();
        args.set("count", count);
        args.set("changed", changed);
        let name = if changed > 0 {
            "more-line-name-changed"
        } else {
            "more-line-name"
        };
        Words {
            line: words.text_with("more-line-more", Some(&args)),
            changed: (changed > 0).then(|| words.text_with("more-line-changed", Some(&args))),
            name: words.text_with(name, Some(&args)),
        }
    }
}

/// The tab drawn of the `tabs` a tool shows: `chosen` where `more` draws it, else the first
/// it draws, the choice kept for when More opens (rule 3). The page and the readouts it asks
/// for both follow it.
pub fn tab_drawn(more: Option<&More>, tabs: usize, chosen: usize) -> usize {
    let drawn = |tab: &usize| more.is_none_or(|more| more.shows_tab(*tab));
    if drawn(&chosen) {
        chosen
    } else {
        (0..tabs).find(drawn).unwrap_or(chosen)
    }
}

#[cfg(test)]
mod tests;
