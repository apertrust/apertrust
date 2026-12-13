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

//! How the app writes paths, sizes and dates in its words, one place for each rule
//! (decision 119): a file's name, a folder's last part, a path under the person's home as
//! `~/…`, a size on disk, a clock's date and time, and why the system refused a file or a
//! folder.

use std::io::ErrorKind;
use std::path::Path;

use apertrust_engine::session::library::DateTime;
use apertrust_engine::session::size_in_unit;
use apertrust_ui::Translator;

/// The last part of `path`, `IMG_2047.ARW`, as text, or nothing where it has none (`/`).
pub fn file_name(path: &Path) -> String {
    (path.file_name()).map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// The last part of `path`, a folder's name or a file's, or the whole path where it has
/// none, a root's (`D:\`, `/`): [`apertrust_base::fs::file_name`] as a `String`.
pub fn last_part(path: &Path) -> String {
    apertrust_base::fs::file_name(path).into_owned()
}

/// Why the system refused a file or a folder, in the person's language: the kinds a
/// person can act on (`io-kind-<id>`), any other as the system gave no reason.
pub fn io_kind(words: &Translator, kind: ErrorKind) -> String {
    let id = match kind {
        ErrorKind::NotFound => "not-found",
        ErrorKind::PermissionDenied => "permission-denied",
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "storage-full",
        ErrorKind::ReadOnlyFilesystem => "read-only",
        ErrorKind::TimedOut => "timed-out",
        _ => "other",
    };
    words.text(&format!("io-kind-{id}"))
}

/// A path as shown: under the person's home as `~/…`.
pub fn home_relative(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// A size on disk, in the units disks count in: "32 MB".
pub fn size(bytes: u64, words: &Translator) -> String {
    let (size, decimals, unit) = size_in_unit(bytes);
    words.format_bytes(size, decimals, unit)
}

/// A clock's date and time, as chrono holds it.
pub fn naive(at: &DateTime) -> Option<chrono::NaiveDateTime> {
    chrono::NaiveDate::from_ymd_opt(i32::from(at.year), u32::from(at.month), u32::from(at.day))?
        .and_hms_opt(
            u32::from(at.hour),
            u32::from(at.minute),
            u32::from(at.second),
        )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn why_the_system_refused_is_worded_in_each_language_by_its_kind() {
        use apertrust_ui::Locale;
        let kinds = [
            (ErrorKind::NotFound, "it isn’t there"),
            (ErrorKind::PermissionDenied, "permission was refused"),
            (ErrorKind::StorageFull, "the disk is full"),
            (ErrorKind::QuotaExceeded, "the disk is full"),
            (ErrorKind::ReadOnlyFilesystem, "the disk is read-only"),
            (ErrorKind::TimedOut, "it took too long to answer"),
            (ErrorKind::BrokenPipe, "the system gave no reason"),
        ];
        let en = Translator::new(Locale::EnGb);
        for (kind, said) in kinds {
            assert_eq!(io_kind(&en, kind), said, "{kind:?}");
            for locale in [Locale::Uk, Locale::Pl] {
                let words = io_kind(&Translator::new(locale), kind);
                assert!(!words.starts_with("io-kind-") && words != said, "{kind:?}");
            }
        }
    }

    #[test]
    fn a_file_name_is_empty_where_a_last_part_is_the_whole_path() {
        let photo = Path::new("/photos/2026/IMG_2047.ARW");
        assert_eq!(file_name(photo), "IMG_2047.ARW");
        assert_eq!(last_part(photo), "IMG_2047.ARW");
        let folder = Path::new("/photos/2026");
        assert_eq!(file_name(folder), "2026");
        assert_eq!(last_part(folder), "2026");
        let root = Path::new("/");
        assert_eq!(file_name(root), "");
        assert_eq!(last_part(root), "/");
    }

    #[test]
    fn a_path_under_home_is_shown_from_the_tilde() {
        let home = PathBuf::from("/Users/anna");
        let at = |path: &str| home_relative(Path::new(path), Some(&home));
        assert_eq!(at("/Users/anna"), "~");
        assert_eq!(at("/Users/anna/Pictures/2026"), "~/Pictures/2026");
        assert_eq!(at("/Volumes/Card/DCIM"), "/Volumes/Card/DCIM");
        assert_eq!(home_relative(Path::new("/Users/anna"), None), "/Users/anna");
    }
}
