// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

use super::{MlStr, lf_strcmp};

#[test]
fn no_string_and_an_empty_one_sort_first_and_equal() {
    assert_eq!(lf_strcmp(None, None), 0);
    assert_eq!(lf_strcmp(Some(""), None), 0);
    assert_eq!(lf_strcmp(None, Some("")), 0);
    assert_eq!(lf_strcmp(None, Some("a")), -1);
    assert_eq!(lf_strcmp(Some("a"), Some("")), 1);
}

#[test]
fn case_and_white_space_runs_do_not_count() {
    let equal = [
        ("Canon", "canon"),
        ("  Canon  EOS ", "canon eos"),
        ("a\tb", "a  b"),
        ("a\nb\r", "A B"),
        ("Ärzte", "ärzte"),
        ("İ", "i"),
        ("x\u{2003}y", "x y"),
    ];
    for (s1, s2) in equal {
        assert_eq!(lf_strcmp(Some(s1), Some(s2)), 0, "{s1:?} {s2:?}");
        assert_eq!(lf_strcmp(Some(s2), Some(s1)), 0, "{s2:?} {s1:?}");
    }
}

#[test]
fn the_first_difference_decides_by_the_characters_difference() {
    assert_eq!(lf_strcmp(Some("a"), Some("b")), -1);
    assert_eq!(lf_strcmp(Some("abz"), Some("ABY")), 1);
    // A space against a letter compares as the space it is read as.
    assert_eq!(
        lf_strcmp(Some("a b"), Some("ab")),
        i32::from(b' ') - i32::from(b'b')
    );
    // A string that goes on after the other ends sorts after it, unless only white space is
    // left.
    assert_eq!(lf_strcmp(Some("abc d"), Some("abc")), 1);
    assert_eq!(lf_strcmp(Some("abc"), Some("abc d")), -1);
    assert_eq!(lf_strcmp(Some("abc"), Some("abcd")), -i32::from(b'd'));
}

#[test]
fn white_space_is_glib_s() {
    // GLib leaves out the vertical tab and the next-line character, which Rust counts.
    assert_ne!(lf_strcmp(Some("a\u{0b}b"), Some("a b")), 0);
    assert_ne!(lf_strcmp(Some("a\u{85}b"), Some("a b")), 0);
    assert_eq!(lf_strcmp(Some("a\u{0c}b"), Some("a b")), 0);
}

#[test]
fn a_multi_language_string_keeps_its_translations() {
    let string = MlStr::new("Canon EOS 40D");
    assert_eq!(string.as_str(), "Canon EOS 40D");
    assert_eq!(string.translations().count(), 0);

    let string = MlStr::add(Some(string), Some("en"), "EOS 40D");
    let string = MlStr::add(Some(string), Some("de"), "EOS 40D (de)");
    assert_eq!(string.as_str(), "Canon EOS 40D");
    assert_eq!(
        string.translations().collect::<Vec<_>>(),
        [("en", "EOS 40D"), ("de", "EOS 40D (de)")]
    );

    // A default string read later replaces the default and keeps the translations.
    let string = MlStr::add(Some(string), None, "EOS 40D");
    assert_eq!(string.as_str(), "EOS 40D");
    assert_eq!(string.translations().count(), 2);
}

#[test]
fn a_translation_before_any_default_makes_its_language_the_default() {
    // lensfun's quirk, as lensfun 0.3.4 reads `<model lang="fr">Objectif</model>` alone.
    let string = MlStr::add(None, Some("fr"), "Objectif");
    assert_eq!(string.as_str(), "fr");
    assert_eq!(
        string.translations().collect::<Vec<_>>(),
        [("Objectif", "")]
    );
}
