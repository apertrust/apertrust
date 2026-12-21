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

//! The icons of the segmented rows' options: the one place a setting's option is given its
//! icon, shown beside its words. Interface's Standard is a laptop and Touch a tablet, the
//! Slider marker's three each its own shape, the Menu button's the app's icon and ☰. The
//! options are found by the ids their types already have, so a row of another setting, or an
//! option listed here that its type drops, draws its words alone.

use apertrust_base::settings::Choice as _;
use apertrust_ui::components::{Marker, MenuButtonStyle};
use apertrust_ui::{Icon, Mode};

use crate::settings::registry::{INTERFACE_MODE, SLIDERS_MARKER, TOOLBAR_MENU_BUTTON};

/// The icon of option `option` of the setting `row`, or none where the setting has no icons.
pub(super) fn of(row: &str, option: &str) -> Option<Icon> {
    if row == INTERFACE_MODE.id {
        Some(match Mode::from_id(option)? {
            Mode::Standard => Icon::Laptop,
            Mode::Touch => Icon::Tablet,
        })
    } else if row == SLIDERS_MARKER.id {
        Some(match Marker::from_id(option)? {
            Marker::Triangle => Icon::MarkerTriangle,
            Marker::Circle => Icon::MarkerCircle,
            Marker::Square => Icon::MarkerSquare,
        })
    } else if row == TOOLBAR_MENU_BUTTON.id {
        Some(match MenuButtonStyle::from_id(option)? {
            MenuButtonStyle::Icon => Icon::AppIcon,
            MenuButtonStyle::Menu => Icon::Menu,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every option of the three rows has an icon, and one no row lists has none.
    #[test]
    fn each_option_of_the_three_rows_has_an_icon() {
        let rows: [(&str, Vec<&str>); 3] = [
            (
                INTERFACE_MODE.id,
                Mode::OPTIONS.iter().map(|o| o.1).collect(),
            ),
            (
                SLIDERS_MARKER.id,
                Marker::OPTIONS.iter().map(|o| o.1).collect(),
            ),
            (
                TOOLBAR_MENU_BUTTON.id,
                MenuButtonStyle::OPTIONS.iter().map(|o| o.1).collect(),
            ),
        ];
        let mut seen = Vec::new();
        for (row, options) in rows {
            for option in options {
                let icon = of(row, option);
                assert!(icon.is_some(), "{row} {option}");
                seen.push(icon);
            }
        }
        seen.sort_by_key(|icon| icon.map(Icon::name));
        seen.dedup();
        assert_eq!(seen.len(), 7, "each option its own icon");
        assert_eq!(of(INTERFACE_MODE.id, "elsewhere"), None);
        assert_eq!(of("locale", "en-gb"), None);
    }
}
