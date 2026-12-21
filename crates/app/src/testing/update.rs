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

//! Fake macOS app bundles and their update packages, for the installer's tests and the
//! app's (decision 149): a folder `X.app/Contents` with its `Info.plist`, its
//! `Resources/package-kind` and an executable whose text says which build it is, and
//! packages made with `tar`.

use std::fs;
use std::path::Path;

use crate::update::install::Bundle;

/// Apertrust Nightly's bundle identifier.
pub(crate) const NIGHTLY: &str = "org.apertrust.Apertrust.Nightly";
/// Apertrust's.
#[cfg(unix)]
pub(crate) const RELEASE: &str = "org.apertrust.Apertrust";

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

/// The package of `bundle`, a gzipped tarball of `entries` of the folder `source`, where
/// Update and Restart downloads it.
#[cfg(unix)]
pub(crate) fn package(bundle: &Bundle, source: &Path, entries: &[&str]) {
    fs::create_dir_all(bundle.staging()).unwrap();
    let made = std::process::Command::new(crate::update::install::TAR)
        .env("COPYFILE_DISABLE", "1")
        .arg("-czf")
        .arg(bundle.package())
        .arg("-C")
        .arg(source)
        .args(entries)
        .status()
        .unwrap();
    assert!(made.success());
}

/// Apertrust Nightly's build 400 packaged for `bundle`, as a nightly release holds it.
#[cfg(unix)]
pub(crate) fn nightly_package(bundle: &Bundle, root: &Path) {
    let source = root.join("source");
    fake_app(&source.join("Apertrust Nightly.app"), NIGHTLY, "app", "400");
    package(bundle, &source, &["Apertrust Nightly.app"]);
}
