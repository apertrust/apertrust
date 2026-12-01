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

/// `edit` writes only over the file it read: one another program changed meanwhile is
/// left as it is, for `edit` to read again.
#[test]
fn the_edit_command_writes_only_over_the_file_it_read() {
    let directory =
        std::env::temp_dir().join(format!("apertrust-cli-stamp-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("IMG.ARW.apxmp");
    std::fs::write(&path, "read").unwrap();
    let read = stamp(&path).unwrap();
    std::fs::write(&path, "another program's").unwrap();
    let written = write_if_unchanged(&path, read, b"ours");
    assert!(!written.unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "another program's");
    let read = stamp(&path).unwrap();
    let written = write_if_unchanged(&path, read, b"ours");
    assert!(written.unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "ours");
    // Another program's bytes of the same size, the modified time set back as it was.
    let read = stamp(&path).unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::fs::write(&path, "them").unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(modified).unwrap();
    drop(file);
    let written = write_if_unchanged(&path, read, b"ours");
    assert!(!written.unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "them");
    // No file as it was read, then one that is there but cannot be read, here a folder
    // in its place: refused, nothing written over it.
    std::fs::remove_file(&path).unwrap();
    let read = stamp(&path).unwrap();
    assert_eq!(read, None);
    std::fs::create_dir(&path).unwrap();
    let written = write_if_unchanged(&path, read, b"ours");
    assert!(written.is_err());
    assert!(path.is_dir());
    std::fs::remove_dir_all(&directory).unwrap();
}
