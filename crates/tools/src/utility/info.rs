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

//! Info, the utility of the active photo at a glance.

use crate::{Reset, Row, Tab, ToolDefinition, Widget};

use super::UtilityDefinition;

/// Info, the active photo at a glance, in no built-in workspace's tabs.
pub const INFO: UtilityDefinition = UtilityDefinition {
    tool: ToolDefinition {
        id: "info",
        tabs: &[Tab {
            id: None,
            rows: &[Row::Custom {
                widget: Widget::Info,
                controls: &[],
            }],
        }],
        before: &[],
        after: &[],
        // It edits nothing and keeps no settings: no ↺, no presets.
        main_controls: &[],
        reset: Reset::None,
        presets: false,
        open_at_first: true,
        menus: &[],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    icon: "info",
    measures: None,
    titles: &[],
    open: &[],
    rows_shown: false,
    tips: &[],
};
