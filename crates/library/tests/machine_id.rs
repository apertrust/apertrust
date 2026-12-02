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

//! The machine id a program gives (decision 122), through `MachineId::give_system` and
//! `current` as Android's app reaches them: a process of its own, since the id is worked out
//! once a run.

use apertrust_library::clock::MachineId;

/// `ANDROID_ID` and the files folder given before the first `current` are its id, hashed as
/// a desktop's system id and home folder are; given again later, they change nothing.
#[test]
fn an_id_given_before_the_first_current_is_this_run_s_and_a_later_one_is_ignored() {
    let android_id = "9774d56d682e549c";
    let files = "/data/user/0/org.apertrust.Apertrust/files";
    MachineId::give_system(android_id.to_owned(), files.to_owned());
    let id = MachineId::current();
    assert_eq!(id, MachineId::from_parts(android_id, files));
    MachineId::give_system("9774d56d682e549d".to_owned(), files.to_owned());
    assert_eq!(MachineId::current(), id);
}
