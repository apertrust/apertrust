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

//! History, the utility of the edit's history (decision 78).

use crate::{MenuEntry, MenuItem, Place, Reset, Row, Section, Tab, ToolDefinition, Widget};

use super::{UtilityDefinition, item, option};

/// History, whose ↺ is Reset Edit, which it adds to the photo's and a thumbnail's menus,
/// with Compress History as a button before it, and whose ⋯ holds Compress History, Truncate History and Create a Style…, then Discard
/// History… apart, as the destructive one.
pub const HISTORY: UtilityDefinition = UtilityDefinition {
    tool: ToolDefinition {
        id: "history",
        tabs: &[Tab {
            id: None,
            rows: &[Row::Custom {
                widget: Widget::History,
                controls: &[],
            }],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::Action("reset"),
        presets: false,
        open_at_first: true,
        menus: &[
            // Reset in the photo's and a thumbnail's menus (decision 91).
            MenuItem {
                place: Place::Photo,
                section: Section::EDIT,
                order: 100,
                entry: MenuEntry::Action("reset"),
            },
            MenuItem {
                place: Place::Thumbnail,
                section: Section::EDIT,
                order: 100,
                entry: MenuEntry::Action("reset"),
            },
            // Its ⋯, four, the most it holds (decision 93).
            option(Section::HISTORY, 100, "compress-history"),
            option(Section::HISTORY, 200, "truncate-history"),
            option(Section::HISTORY, 300, "create-style"),
            option(Section(5000), 100, "discard-history"),
        ],
        // Compress History, ⋯'s first item, as a button left of ↺ (decision 93).
        header: &[item("compress-history", "compress-history")],
        // The edit's actions for the Toolbar, the default's among them (decision 92).
        toolbar: &[
            item("reset", "reset"),
            item("undo", "undo"),
            item("redo", "redo"),
            item("copy-edit", "copy"),
            item("apply-edit", "apply"),
            item("copy-apply-parts", "copy"),
        ],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    icon: "history",
    measures: None,
    titles: &[],
    open: &[],
    rows_shown: false,
    tips: &[],
};
