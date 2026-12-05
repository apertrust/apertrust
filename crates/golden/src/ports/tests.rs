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

//! The cases' plans as the harness makes them.

use super::plan_context;
use crate::cases::CASES;

/// The golden harness never has a photo mode on (decision 124): its plans are
/// darktable-cli's, with no module focused, so no case's context names an operation's view,
/// the cases whose context needs no image file among them, rotate and perspective's.
#[test]
fn no_case_s_plan_has_a_photo_mode_on() {
    let mut checked = 0;
    for case in CASES
        .iter()
        .filter(|case| matches!(case.operation, "hazeremoval" | "ashift"))
    {
        let context = plan_context(case, 640, 480).unwrap();
        assert_eq!(context.photo_mode, None, "{}", case.name);
        checked += 1;
    }
    assert!(checked > 0);
}
