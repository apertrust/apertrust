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

//! What macOS and Android share of the second start (decision 89): no channel, so a start
//! that finds the instance running is refused.

use crate::instance::Start;
use crate::testing::instance::{Fixture, end, photo, second, spawn};

/// On macOS a second start, in another process, is refused: Apertrust is already
/// running with that folder.
#[test]
fn a_second_start_is_refused_on_macos() {
    let fixture = Fixture::new("macos");
    let (child, _out) = spawn("serve", &fixture);
    let Start::Ended(why) = second(&fixture, photo()) else {
        panic!("not refused");
    };
    assert!(why.contains("already running"), "{why}");
    end(child);
}
