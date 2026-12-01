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

//! The session's handle with no engine thread: the count of the commands sent.

use super::*;

/// The values are due through the last command sent that the session reports them after:
/// a command on the edit moves it, one off the edit (a photo closed, its metadata set)
/// does not.
#[test]
fn values_are_due_through_the_last_command_that_reports_them() {
    let mut counter = Counter {
        sent: 0,
        valued: 0,
        commands: None,
    };
    assert_eq!(counter.send(Command::Undo), 1);
    assert_eq!(counter.valued, 1);
    counter.send(Command::Close);
    assert_eq!(counter.valued, 1, "Close reports no values");
    counter.send(Command::Redo);
    assert_eq!(counter.valued, 3);
    assert!(Command::Undo.reports_values() && !Command::Close.reports_values());
}
