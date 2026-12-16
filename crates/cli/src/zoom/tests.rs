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

/// The drag's start is skipped only where its tool is on and its control at FROM: a tool
/// that is off holds FROM and renders nothing of it.
#[test]
fn the_drags_start_is_skipped_only_for_a_tool_on_at_from() {
    for (on, value, from, skipped) in [
        (true, Some(0.5), 0.5, true),
        (false, Some(0.5), 0.5, false),
        (true, Some(0.0), 0.5, false),
        (false, Some(0.0), 0.5, false),
        (true, None, 0.5, false),
        (false, None, 0.5, false),
    ] {
        assert_eq!(
            starts_at_from(on, value, from),
            skipped,
            "on {on}, at {value:?}, FROM {from}"
        );
    }
}
