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

//! [`NameFolding`], how file names are compared as the disk compares them, so a sidecar
//! is matched to its raw whatever the case or Unicode form its name was typed or stored
//! in (`IMG_1.CR3` and `img_1.cr3.apxmp`; `Café` with its é composed or as `e` and a
//! combining accent, which macOS hands names back as).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use icu_normalizer::ComposingNormalizerBorrowed;

/// What the disk ignores in a name, which the names are folded by before they are
/// compared. The default is the platform's default volumes', not asked of the volume
/// ([`apertrust_base::fs::CASE_INSENSITIVE`] and [`apertrust_base::fs::FORM_INSENSITIVE`]),
/// which a test sets whatever its host is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameFolding {
    /// Letters' case: macOS and Windows.
    pub case: bool,
    /// The Unicode form, composed or decomposed: macOS.
    pub form: bool,
}

impl Default for NameFolding {
    fn default() -> Self {
        Self {
            case: apertrust_base::fs::CASE_INSENSITIVE,
            form: apertrust_base::fs::FORM_INSENSITIVE,
        }
    }
}

impl NameFolding {
    /// Names that are compared exactly.
    pub const EXACT: Self = Self {
        case: false,
        form: false,
    };

    /// `name` as it is compared: lower case where the case is folded, in Unicode's
    /// composed form (NFC) where the form is. The name itself where there is nothing to
    /// fold.
    pub fn key<'a>(&self, name: &'a str) -> Cow<'a, str> {
        let name = if self.case {
            let lower = name.to_lowercase();
            if lower == name {
                Cow::Borrowed(name)
            } else {
                Cow::Owned(lower)
            }
        } else {
            Cow::Borrowed(name)
        };
        if !self.form {
            return name;
        }
        match ComposingNormalizerBorrowed::new_nfc().normalize(&name) {
            Cow::Borrowed(_) => name,
            Cow::Owned(composed) => Cow::Owned(composed),
        }
    }
}

/// The files of one kind in a folder, a raw's companions by the raw each belongs to
/// (`NAME.RAF` plus a suffix), looked up under the folding.
pub(crate) struct Companions<'a> {
    folding: NameFolding,
    suffix: &'a str,
    names: &'a HashSet<String>,
    by_raw: HashMap<Cow<'a, str>, &'a String>,
}

impl<'a> Companions<'a> {
    /// The `names`, each ending in `suffix`, filed under the name before it, folded. Where
    /// the folding makes two names one raw's, the first in order is its.
    pub fn new(folding: NameFolding, suffix: &'a str, names: &'a HashSet<String>) -> Self {
        let mut sorted: Vec<&String> = names.iter().collect();
        sorted.sort_unstable();
        let mut by_raw = HashMap::with_capacity(sorted.len());
        for name in sorted {
            if let Some(raw) = name.strip_suffix(suffix) {
                by_raw.entry(folding.key(raw)).or_insert(name);
            }
        }
        Self {
            folding,
            suffix,
            names,
            by_raw,
        }
    }

    /// The companion of the raw `raw`: the one named as the raw is, plus the suffix,
    /// where there is one, else the one whose name the folding makes the same.
    pub fn of(&self, raw: &str) -> Option<&'a String> {
        let exact = format!("{raw}{}", self.suffix);
        if let Some(name) = self.names.get(&exact) {
            return Some(name);
        }
        self.by_raw.get(&self.folding.key(raw)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each folding sees as one the names it ignores a difference of, and keeps apart
    /// the rest, as data: a name's case, its é composed (`\u{e9}`) or decomposed
    /// (`e\u{301}`), and a real difference that no folding hides.
    #[test]
    fn a_name_is_folded_by_what_the_disk_ignores() {
        const EXACT: NameFolding = NameFolding::EXACT;
        const CASE: NameFolding = NameFolding {
            case: true,
            form: false,
        };
        const FORM: NameFolding = NameFolding {
            case: false,
            form: true,
        };
        const BOTH: NameFolding = NameFolding {
            case: true,
            form: true,
        };
        let cases = [
            ("IMG_1.CR3", "img_1.cr3", [false, true, false, true]),
            (
                "Caf\u{e9}.RAF",
                "Cafe\u{301}.RAF",
                [false, false, true, true],
            ),
            (
                "Caf\u{e9}.RAF",
                "CAFE\u{301}.raf",
                [false, false, false, true],
            ),
            ("IMG_1.CR3", "IMG_1.CR3", [true, true, true, true]),
            ("IMG_1.CR3", "IMG_2.CR3", [false, false, false, false]),
            ("Caf\u{e9}.RAF", "Cafe.RAF", [false, false, false, false]),
        ];
        for (a, b, same) in cases {
            for (folding, same) in [EXACT, CASE, FORM, BOTH].into_iter().zip(same) {
                assert_eq!(
                    folding.key(a) == folding.key(b),
                    same,
                    "{a:?} and {b:?} under {folding:?}"
                );
            }
        }
    }

    /// Where the folding makes two names one raw's, as on a volume that tells them apart
    /// under a platform that folds, the raw takes the one named as it is, and the other
    /// is no one's; set apart from the disk, which on a folding host holds one of them.
    #[test]
    fn a_raw_takes_the_companion_of_its_own_name_before_a_folded_one() {
        let case = NameFolding {
            case: true,
            form: false,
        };
        let names: HashSet<String> = ["IMG_1.CR3.apxmp", "img_1.cr3.apxmp", "IMG_2.CR3.apxmp"]
            .map(String::from)
            .into();
        let companions = Companions::new(case, ".apxmp", &names);
        let of = |raw| companions.of(raw).map(String::as_str);
        assert_eq!(of("img_1.cr3"), Some("img_1.cr3.apxmp"));
        assert_eq!(of("IMG_1.CR3"), Some("IMG_1.CR3.apxmp"));
        assert_eq!(of("Img_2.Cr3"), Some("IMG_2.CR3.apxmp"));
        assert_eq!(of("IMG_3.CR3"), None);
        assert_eq!(
            Companions::new(NameFolding::EXACT, ".apxmp", &names).of("Img_2.Cr3"),
            None
        );
    }
}
