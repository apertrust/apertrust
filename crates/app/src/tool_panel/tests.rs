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
use apertrust_ui::{Locale, Translator};

#[test]
fn a_tool_s_title_is_its_own_message_a_utility_s_its_section_s() {
    let words = Translator::new(Locale::EnGb);
    assert_eq!(tool_title(&words, "exposure"), "Exposure");
    assert_eq!(tool_title(&words, "export"), "Export");
    assert_eq!(title_message("history"), "section-history");
}
