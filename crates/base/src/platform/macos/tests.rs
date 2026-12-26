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

use std::path::{Path, PathBuf};

use crate::process::{Reveal, reveal_command};

#[test]
fn finder_selects_a_file_and_opens_a_folder() {
    let file = Reveal::File(PathBuf::from("/out/a b.jpg"));
    let (program, args) = reveal_command(&file);
    assert_eq!(
        (program, args),
        ("open", vec!["-R".into(), "/out/a b.jpg".into()])
    );
    let folder = Reveal::Folder(PathBuf::from("/out"));
    let (program, args) = reveal_command(&folder);
    assert_eq!((program, args), ("open", vec!["/out".into()]));
    // A relative name starting with a dash is made absolute, never read as an option.
    let dashed = Reveal::Folder(PathBuf::from("-p"));
    let (_, args) = reveal_command(&dashed);
    assert!(Path::new(&args[0]).is_absolute(), "{args:?}");
}

#[test]
fn the_package_s_resources_are_the_bundle_s() {
    let folder = crate::folders::package_resources(Path::new("/x/bin/apertrust-nightly")).unwrap();
    assert!(folder.ends_with("bin/../Resources"), "{}", folder.display());
}
