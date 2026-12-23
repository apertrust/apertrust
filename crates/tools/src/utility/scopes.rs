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

//! Scopes, the utility that measures the finished picture.

use crate::about::WorksOn;
use crate::{Reset, Row, Section, Tab, ToolDefinition, Widget};

use super::{UtilityDefinition, option};

/// Scopes, which measures the finished picture, its ⋯ holding Show Clipping Marks, which
/// shows or hides the bands on the graph's edges where pixels clip.
pub const SCOPES: UtilityDefinition = UtilityDefinition {
    tool: ToolDefinition {
        id: "scopes",
        tabs: &[Tab {
            id: None,
            rows: &[Row::Custom {
                widget: Widget::Scopes,
                controls: &[],
            }],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::None,
        presets: false,
        open_at_first: true,
        menus: &[option(Section::VIEW, 100, "scopes-clipping-marks")],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    icon: "histogram",
    measures: Some(WorksOn::Display),
    titles: &[],
    open: &[],
    rows_shown: false,
    tips: &[],
};
