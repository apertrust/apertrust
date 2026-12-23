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

//! Fake macOS app bundles, for the installer's tests and the app's (decision 149): a folder
//! `X.app/Contents` with its `Info.plist`, its `Resources/package-kind` and an executable
//! whose text says which build it is. The packages made of them with `tar` are the Unix
//! platforms' tests' own (`platform/unix/tests.rs`).

use std::fs;
use std::path::Path;

use crate::update::install::Bundle;

/// Apertrust Nightly's bundle identifier.
pub(crate) const NIGHTLY: &str = "org.apertrust.Apertrust.Nightly";
/// A property list as the packages write it, naming `identifier`.
pub(crate) fn plist(identifier: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key>
	<string>apertrust-nightly</string>
	<key>CFBundleDocumentTypes</key>
	<array>
		<dict>
			<key>CFBundleTypeName</key>
			<string>Raw photo</string>
		</dict>
	</array>
	<key>CFBundleIdentifier</key>
	<string>{identifier}</string>
</dict>
</plist>
"#
    )
}

/// A fake app bundle at `path`: its identifier, its package kind's word and its build,
/// which its executable holds.
pub(crate) fn fake_app(path: &Path, identifier: &str, kind: &str, build: &str) {
    let contents = path.join("Contents");
    fs::create_dir_all(contents.join("MacOS")).unwrap();
    fs::create_dir_all(contents.join("Resources")).unwrap();
    fs::write(contents.join("Info.plist"), plist(identifier)).unwrap();
    fs::write(contents.join("Resources/package-kind"), format!("{kind}\n")).unwrap();
    fs::write(contents.join("MacOS/apertrust-nightly"), build).unwrap();
}

/// The build of the app at `path`, as its executable says.
pub(crate) fn build(path: &Path) -> String {
    fs::read_to_string(path.join("Contents/MacOS/apertrust-nightly")).unwrap()
}

/// The running Apertrust Nightly, build 392, as a person renamed it, in `Applications`
/// under `root`.
pub(crate) fn running(root: &Path) -> Bundle {
    let path = root.join("Applications/My Apertrust.app");
    fake_app(&path, NIGHTLY, "app", "392");
    Bundle::at(path)
}
