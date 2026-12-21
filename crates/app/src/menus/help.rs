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

//! Help in a menu (decision 97; `docs/gui.md`, Help and the Apertrust Guide): one item,
//! last, a line before it, the one way every menu offering Help adds it.

use apertrust_ui::{Translator, popup};

use super::bar::tip_words;
use crate::actions::{self, ActionId, Bound, State};

/// Help at the end of `entries`, a line before it where they hold anything: the item of
/// `id`, `section-help` in a tool's ⋯ or `help` in a place's menu, in its action's words
/// with no keys, enabled where Help in a menu can run in `state`, on the menu's own tool or
/// place ([`actions::help_runs`]), else drawn disabled, saying why where Help cannot run
/// ([`actions::why_unavailable`]). Nothing for an action the registry does not declare.
pub fn add_help(
    entries: &mut Vec<popup::Entry>,
    id: ActionId,
    bound: Bound<'_>,
    state: &State,
    tr: &Translator,
) {
    let Some(action) = bound.registry.action(id) else {
        return;
    };
    let mut item =
        popup::Item::new(id.0, tr.menu_text(action.message)).enabled(actions::help_runs(state));
    if let Some(why) = actions::why_unavailable(id, state) {
        item = item.tip(tip_words(why, tr));
    }
    if !entries.is_empty() {
        entries.push(popup::Entry::Separator);
    }
    entries.push(item.into());
}
