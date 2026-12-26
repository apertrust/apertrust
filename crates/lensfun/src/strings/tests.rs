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

use super::{
    FuzzyStrCmp, MlStr, casefold, glib_isspace, glib_tolower, lf_mlstrcmp, lf_strcmp, split,
};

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

/// `tests/fixtures/unicode.txt`: each code point GLib lower-cases, folds or reads as white
/// space, as `lensfun-dump unicode` wrote them.
fn glib_unicode() -> Vec<(char, char, String, bool)> {
    let text = include_str!("../../tests/fixtures/unicode.txt");
    let hex = |s: &str| char::from_u32(u32::from_str_radix(s, 16).unwrap()).unwrap();
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let fold = fields[2].split(' ').map(hex).collect();
            (hex(fields[0]), hex(fields[1]), fold, fields[3] == "1")
        })
        .collect()
}

#[test]
fn every_code_point_lower_cases_folds_and_spaces_as_glib_s() {
    let listed = glib_unicode();
    assert!(listed.len() > 1_500, "{}", listed.len());
    for (c, lower, fold, space) in &listed {
        assert_eq!(
            glib_tolower(*c),
            *lower,
            "lower case of U+{:04X}",
            *c as u32
        );
        assert_eq!(
            casefold(&c.to_string()),
            *fold,
            "folding of U+{:04X}",
            *c as u32
        );
        assert_eq!(glib_isspace(*c), *space, "white space U+{:04X}", *c as u32);
    }
    // Every code point the dump leaves out is its own lower case and folding, and no space.
    let listed: std::collections::HashSet<char> = listed.iter().map(|entry| entry.0).collect();
    for c in (1..=char::MAX as u32).filter_map(char::from_u32) {
        if !listed.contains(&c) {
            assert_eq!(glib_tolower(c), c, "U+{:04X}", c as u32);
            assert_eq!(
                casefold(&c.to_string()),
                c.to_string(),
                "U+{:04X}",
                c as u32
            );
            assert!(!glib_isspace(c), "U+{:04X}", c as u32);
        }
    }
}

#[test]
fn a_name_splits_into_sorted_folded_words_by_character_class() {
    let cases: [(&str, &[&str]); 9] = [
        (
            "Canon EF 50mm f/1.4 USM",
            &["1.4", "50", "canon", "ef", "mm", "usm"],
        ),
        // A run of digits takes its points; letters end it, as punctuation does.
        ("EF100mm", &["100", "ef", "mm"]),
        ("1.4.2x", &["1.4.2", "x"]),
        // A run of punctuation is one word; one mark alone is dropped, but "+" and "*".
        ("DA* 50-135mm [IF]", &["*", "135", "50", "da", "if", "mm"]),
        ("a -- b + c", &["+", "--", "a", "b", "c"]),
        // The letter "f" alone is dropped, in either case, but not within a word.
        ("F f ff f2.8", &["2.8", "ff"]),
        // Bytes above 127 are other characters, folded as GLib folds them.
        ("Straße ΣΑΣ", &["strasse", "σασ"]),
        ("\t\n ", &[]),
        ("", &[]),
    ];
    for (text, words) in cases {
        assert_eq!(split(text), words, "{text:?}");
    }
}

#[test]
fn every_pattern_word_must_be_in_the_match_by_default() {
    let fuzzy = FuzzyStrCmp::new(Some("EF 50mm f/1.4 USM"), true);
    // 5 words of 5, against 6: 200 × 5 / 11.
    assert_eq!(fuzzy.compare("Canon EF 50mm f/1.4 USM"), 90);
    assert_eq!(fuzzy.compare("ef50mm F/1.4 usm"), 100);
    assert_eq!(fuzzy.compare("Canon EF 50mm f/1.8 USM"), 0);
    assert_eq!(fuzzy.compare("EF 50mm"), 0);
    assert_eq!(fuzzy.compare(""), 0);
    // A word the pattern repeats must be in the match twice.
    let twice = FuzzyStrCmp::new(Some("50 50"), true);
    assert_eq!(twice.compare("50"), 0);
    assert_eq!(twice.compare("50 50"), 100);
    // A pattern with no words matches nothing.
    assert_eq!(FuzzyStrCmp::new(Some("f -"), true).compare("f -"), 0);
    assert_eq!(FuzzyStrCmp::new(None, true).compare("a"), 0);
}

#[test]
fn a_loose_match_scores_the_words_found() {
    let fuzzy = FuzzyStrCmp::new(Some("EF 50mm f/1.4 USM II"), false);
    // 5 of 6 words found, against 6: 200 × 5 / 12.
    assert_eq!(fuzzy.compare("Canon EF 50mm f/1.4 USM"), 83);
    // A missing word lets the walk go on from where it was.
    assert_eq!(fuzzy.compare("a mm zz"), 200 / 9);
    assert_eq!(fuzzy.compare("x y"), 0);
}

#[test]
fn a_multi_language_match_takes_its_best_variant() {
    let fuzzy = FuzzyStrCmp::new(Some("festes Objektiv"), true);
    let name = MlStr::add(
        Some(MlStr::new("Fixed lens")),
        Some("de"),
        "festes Objektiv",
    );
    assert_eq!(fuzzy.compare_ml(Some(&name)), 100);
    assert_eq!(fuzzy.compare_ml(None), 0);
    // The walk stops at an empty translation, as lensfun's does.
    let empty = MlStr::add(Some(MlStr::new("x")), Some("en"), "");
    assert_eq!(empty.variants().collect::<Vec<_>>(), ["x"]);
    assert_eq!(MlStr::new("").variants().count(), 0);
}

#[test]
fn a_maker_equals_a_multi_language_string_by_any_variant() {
    let maker = MlStr::add(Some(MlStr::new("Zenit")), Some("ru"), "КМЗ");
    assert_eq!(lf_mlstrcmp(Some("zenit"), Some(&maker)), 0);
    assert_eq!(lf_mlstrcmp(Some(" кмз "), Some(&maker)), 0);
    // Otherwise the default string's comparison.
    assert_eq!(
        lf_mlstrcmp(Some("Canon"), Some(&maker)),
        lf_strcmp(Some("Canon"), Some("Zenit"))
    );
    assert_eq!(lf_mlstrcmp(None, None), 0);
    assert_eq!(lf_mlstrcmp(None, Some(&maker)), -1);
    assert_eq!(lf_mlstrcmp(Some(""), None), 1);
}
