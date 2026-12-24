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

//! What the system's own flags say of a file or a folder, beyond its name: a folder
//! Finder or Explorer hides, a Mac package Finder shows as one file, and the flags and
//! attributes a cloud provider's placeholder carries, read from the metadata already read.

use std::fs;

use crate::platform;

/// The extensions of the folders the system's file manager shows as one file, in lower
/// case and without their dot: the Mac's packages (`app`, `bundle`, `framework`,
/// `photoslibrary`, `plugin`); none elsewhere, where a folder is a folder whatever its name.
pub const PACKAGE_EXTENSIONS: &[&str] = platform::PACKAGE_EXTENSIONS;

/// Whether the system's own flag hides the folder `entry` names: Finder's `UF_HIDDEN` on
/// the Mac, read with one `lstat`, the hidden attribute on Windows, from the directory
/// listing's own data, and no flag elsewhere, asked with no call. A folder whose flags
/// cannot be read is not hidden.
pub fn hidden_by_flag(entry: &fs::DirEntry) -> bool {
    platform::hidden_by_flag(entry)
}

/// The Mac's file flags of the file `metadata` describes, its `st_flags`; none elsewhere.
pub fn file_flags(metadata: &fs::Metadata) -> Option<u32> {
    platform::file_flags(metadata)
}

/// Windows' attributes of the file `metadata` describes, its `dwFileAttributes`; none
/// elsewhere.
pub fn file_attributes(metadata: &fs::Metadata) -> Option<u32> {
    platform::file_attributes(metadata)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder just made is not hidden, and a file just written carries the flags of one
    /// system at most, wherever the test runs.
    #[test]
    fn a_new_folder_is_shown_and_a_new_file_has_one_system_s_flags() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("Day")).unwrap();
        fs::write(dir.path().join("A.ARW"), b"a raw").unwrap();
        let entries: Vec<fs::DirEntry> = (fs::read_dir(dir.path()).unwrap())
            .map(Result::unwrap)
            .collect();
        let folder = entries
            .iter()
            .find(|entry| entry.file_name() == "Day")
            .unwrap();
        assert!(!hidden_by_flag(folder));
        let meta = fs::metadata(dir.path().join("A.ARW")).unwrap();
        assert!(file_flags(&meta).is_none() || file_attributes(&meta).is_none());
    }

    /// The packages' extensions are as the caller compares them: lower case, no dot.
    #[test]
    fn package_extensions_are_lower_case_with_no_dot() {
        for extension in PACKAGE_EXTENSIONS {
            assert!(
                !extension.is_empty() && !extension.contains('.'),
                "{extension}"
            );
            assert_eq!(extension.to_ascii_lowercase(), *extension);
        }
    }
}
