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

//! What a run that stages a file in a folder of its own asks of the system: the folder
//! made its owner's alone, and the file linked into it, or copied where the system links
//! only with a privilege.

use std::fs::DirBuilder;
use std::io;
use std::path::Path;

use crate::platform;

/// Has `builder` make its folder for its owner alone: mode 0700 on Unix; nothing on
/// Windows, where a new folder takes its parent's permissions.
pub fn owner_only(builder: &mut DirBuilder) {
    platform::owner_only(builder);
}

/// Makes `link` the file `original`: a symbolic link to it on Unix, a copy of it on
/// Windows, where a symbolic link needs a privilege or developer mode.
pub fn link_or_copy(original: &Path, link: &Path) -> io::Result<()> {
    platform::link_or_copy(original, link)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A folder made its owner's alone holds a file linked or copied into it, which reads
    /// as the original, wherever the test runs.
    #[test]
    fn a_file_staged_in_a_folder_of_its_own_reads_as_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("A.ARW");
        fs::write(&original, b"a raw").unwrap();
        let folder = dir.path().join("run");
        let mut builder = DirBuilder::new();
        owner_only(&mut builder);
        builder.create(&folder).unwrap();
        let link = folder.join("A.ARW");
        link_or_copy(&original, &link).unwrap();
        assert_eq!(fs::read(&link).unwrap(), b"a raw");
    }
}
