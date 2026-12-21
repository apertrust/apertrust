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

use super::*;
use crate::testing::actions::registry;

mod title_case;

#[test]
fn a_choice_names_its_action_by_id() {
    assert_eq!(chosen(registry(), "settings"), Some(ActionId::SETTINGS));
    assert_eq!(
        chosen(registry(), ActionId::PANEL_TABS[3].0),
        Some(ActionId::PANEL_TABS[3])
    );
    assert_eq!(chosen(registry(), "no-such-action"), None);
}
