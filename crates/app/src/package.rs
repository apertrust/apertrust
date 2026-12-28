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

//! The package this install came in, which tools/package.sh writes beside the app as a
//! file, `package-kind`, holding one word (decision 149, How an install knows its kind;
//! docs/packaging.md, The package's kind). One binary goes into several packages, so the
//! kind is never a constant built in, nor guessed from the folder the app runs in. The
//! file is in the package's resources folder, which
//! `apertrust_base::folders::package_resources` says:
//!
//! - macOS: `Contents/Resources/package-kind` of the bundle;
//! - Windows: beside the executable;
//! - Linux: `share/<name>/package-kind` of the prefix the executable's `bin` is in, the
//!   name the executable's own, or the tarball's `<name>/package-kind` in `XDG_DATA_HOME`
//!   where its installer puts `share/` there.
//!
//! A build from `cargo run` has no file, so no kind. The Android app's kind is an asset of
//! its APK, which nothing reads yet, so an Android app offers no update check meanwhile.

use std::path::{Path, PathBuf};

use apertrust_base::folders;

use crate::platform;

/// The file's name in every package.
pub(crate) const FILE: &str = folders::PACKAGE_KIND;

/// The kind of package an install came in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    /// The macOS app bundle, as the disk image holds it.
    App,
    /// The Windows installer, NSIS.
    Installer,
    /// The Windows portable zip.
    Zip,
    /// The AppImage.
    AppImage,
    /// The `.deb`.
    Deb,
    /// The `.rpm`.
    Rpm,
    /// The Linux tarball.
    Tarball,
    /// The snap.
    Snap,
    /// The Android APK.
    Apk,
}

/// Each kind's word, as `tools/package.sh` writes it and the version list's `packages` names it.
const WORDS: [(&str, PackageKind); 9] = [
    ("app", PackageKind::App),
    ("nsis", PackageKind::Installer),
    ("zip", PackageKind::Zip),
    ("appimage", PackageKind::AppImage),
    ("deb", PackageKind::Deb),
    ("rpm", PackageKind::Rpm),
    ("tarball", PackageKind::Tarball),
    ("snap", PackageKind::Snap),
    ("apk", PackageKind::Apk),
];

impl PackageKind {
    /// The kind a file's word names, or None for a word that names none.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        WORDS
            .iter()
            .find_map(|&(word, kind)| (word == text).then_some(kind))
    }

    /// The kind's word, the one its package records.
    pub fn word(self) -> &'static str {
        WORDS
            .iter()
            .find_map(|&(word, kind)| (kind == self).then_some(word))
            .expect("every kind has a word")
    }
}

/// This install's package kind, None for a build that is in no package (`cargo run`).
pub fn kind() -> Option<PackageKind> {
    kind_of(&std::env::current_exe().ok()?)
}

/// Whether this install offers the update check: the setting `updates.check`, Welcome's
/// Updates page and Settings' row. A snap has none, its store updating it (decision 149), nor
/// has an Android app, whose kind nothing reads yet, so no check could tell which version to
/// look for; every other install has, a build in no package among them. Read once.
pub fn offers_update_check() -> bool {
    static OFFERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFFERED.get_or_init(|| offers_check(kind(), platform::KIND_UNREAD))
}

/// Whether an install of `kind` offers the update check, `unread` where the platform's
/// package kind is never read (`platform::KIND_UNREAD`).
fn offers_check(kind: Option<PackageKind>, unread: bool) -> bool {
    kind != Some(PackageKind::Snap) && !(unread && kind.is_none())
}

/// The kind of the package the executable `exe` is in: None where its package has no file,
/// or one holding a word that names no kind.
fn kind_of(exe: &Path) -> Option<PackageKind> {
    PackageKind::parse(&std::fs::read_to_string(kind_file(exe)?).ok()?)
}

/// Where the package kind's file is for the executable `exe`: in its package's resources
/// folder. None where the platform keeps them in no folder, as the Android app's APK.
fn kind_file(exe: &Path) -> Option<PathBuf> {
    Some(folders::package_resources(exe).ok()?.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An install, its kind file holding `text` (none: no file), and the executable's path
    /// in it. Where each platform puts the file is `apertrust-base`'s to test.
    fn install(root: &Path, text: Option<&str>) -> PathBuf {
        let exe = root.join("prefix/bin/apertrust");
        let file = kind_file(&exe).expect("the package keeps its resources in a folder");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        if let Some(text) = text {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        exe
    }

    #[test]
    fn every_kind_is_read_from_the_file_a_package_carries() {
        for (word, kind) in WORDS {
            let root = tempfile::tempdir().unwrap();
            // The script writes the word and a newline.
            let exe = install(root.path(), Some(&format!("{word}\n")));
            assert_eq!(kind_of(&exe), Some(kind), "{word}");
        }
    }

    #[test]
    fn only_a_snap_has_no_update_check() {
        assert!(!offers_check(Some(PackageKind::Snap), false));
        assert!(offers_check(None, false), "a build in no package");
        for (_, kind) in WORDS {
            assert_eq!(
                offers_check(Some(kind), false),
                kind != PackageKind::Snap,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn an_android_app_with_no_kind_has_no_update_check() {
        // Nothing reads the APK's kind yet, so a check could only say it cannot tell which
        // version to look for; the APK is sent to the download page instead.
        assert!(!offers_check(None, true));
        assert!(
            offers_check(Some(PackageKind::Apk), true),
            "an APK whose kind is read"
        );
    }

    #[test]
    fn a_kind_names_the_word_it_was_read_from() {
        for (word, kind) in WORDS {
            assert_eq!(kind.word(), word);
            assert_eq!(PackageKind::parse(word), Some(kind));
        }
    }

    #[test]
    fn no_file_is_no_kind() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(kind_of(&install(root.path(), None)), None);
    }

    #[test]
    fn an_unknown_or_empty_word_is_no_kind() {
        for text in ["", "\n", "flatpak\n", "App\n", "deb rpm"] {
            let root = tempfile::tempdir().unwrap();
            assert_eq!(kind_of(&install(root.path(), Some(text))), None, "{text:?}");
        }
    }
}
