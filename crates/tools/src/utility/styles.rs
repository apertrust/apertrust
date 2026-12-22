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

//! Styles, the utility of the styles (decision 106).

use crate::{Reset, Row, Section, Tab, ToolDefinition, Widget};

use super::{UtilityDefinition, option};

/// Styles, whose ⋯ holds Create a Style… (decision 106).
pub const STYLES: UtilityDefinition = UtilityDefinition {
    tool: ToolDefinition {
        id: "styles",
        tabs: &[Tab {
            id: None,
            rows: &[Row::Custom {
                widget: Widget::Styles,
                controls: &[],
            }],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::None,
        presets: false,
        open_at_first: false,
        // Its ⋯ begins with Create a Style…; Mode ▸, Import Style… and Export Style…
        // are the app's own items after it (decision 106).
        menus: &[option(Section::HISTORY, 100, "create-style")],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    icon: "swatch-book",
    measures: None,
    titles: &[],
    open: &[],
    rows_shown: false,
    tips: &[],
};
