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

//! Collections, the Photos tab's first utility.

use crate::{Reset, Row, Tab, ToolDefinition, Widget};

use super::{UtilityDefinition, item};

/// Collections, the Photos tab's first.
pub const COLLECTIONS: UtilityDefinition = UtilityDefinition {
    tool: ToolDefinition {
        id: "collections",
        tabs: &[Tab {
            id: None,
            rows: &[
                Row::Custom {
                    widget: Widget::CollectionsTopLine,
                    controls: &[],
                },
                Row::Custom {
                    widget: Widget::CollectionsGroups,
                    controls: &[],
                },
            ],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::None,
        presets: false,
        open_at_first: true,
        menus: &[],
        header: &[],
        // View › Collections, its tab chosen (decision 92).
        toolbar: &[item("show-collections", "library")],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    icon: "library",
    measures: None,
    titles: &[],
    open: &[],
    rows_shown: false,
    tips: &[],
};
