// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/auxfun.cpp)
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

//! lensfun's strings: its multi-language strings (`lfMLstr`, `lf_mlstr_add`) and its
//! comparison of names (`_lf_strcmp`), on GLib's Unicode functions.

/// A multi-language string, lensfun's `lfMLstr`: a default string, then any number of
/// translations, each a language code and its string, as the database's `lang` attribute
/// gives them.
///
/// It keeps lensfun's layout, every part ended by a NUL and the whole by another, so its
/// quirks stay lensfun's: a translation added before any default string makes its language
/// code the default, and an empty part ends the list early.
#[derive(Clone, PartialEq, Eq)]
pub struct MlStr {
    /// The parts as lensfun lays them out in memory, each followed by a NUL, then a NUL.
    bytes: String,
}

impl MlStr {
    /// A multi-language string of a default string alone.
    pub fn new(default: &str) -> MlStr {
        MlStr::add(None, None, default)
    }

    /// `lf_mlstr_add(string, lang, value)`: with no language, `value` replaces the default
    /// string and the translations stay; with one, the language and `value` are added after
    /// the parts before the first empty one.
    pub(crate) fn add(string: Option<MlStr>, lang: Option<&str>, value: &str) -> MlStr {
        let old = string.map(|string| string.bytes).unwrap_or_default();
        // lensfun's `str_len`: the parts up to the first empty one, with their NULs.
        let parts = Self::parts_len(&old);
        let mut bytes = String::with_capacity(parts + value.len() + 8);
        match lang {
            None => {
                let default = old.find('\0').map_or(0, |end| end + 1);
                bytes.push_str(value);
                bytes.push('\0');
                bytes.push_str(&old[default.min(parts)..parts]);
            }
            Some(lang) => {
                bytes.push_str(&old[..parts]);
                bytes.push_str(lang);
                bytes.push('\0');
                bytes.push_str(value);
                bytes.push('\0');
            }
        }
        bytes.push('\0');
        MlStr { bytes }
    }

    /// The length of the parts lensfun's `lf_mlstr_add` keeps: the default string and every
    /// part after it up to the first empty one, each with its NUL.
    fn parts_len(bytes: &str) -> usize {
        let bytes = bytes.as_bytes();
        let Some(end) = bytes.iter().position(|&byte| byte == 0) else {
            return 0;
        };
        let mut len = end + 1;
        while bytes.get(len).is_some_and(|&byte| byte != 0) {
            let part = bytes[len..]
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(bytes.len() - len);
            len += part + 1;
        }
        len
    }

    /// The default string, which lensfun compares and sorts by.
    pub fn as_str(&self) -> &str {
        self.bytes.split('\0').next().unwrap_or_default()
    }

    /// The translations, each a language code and its string, in the order they were read,
    /// as `lf_mlstr_get` walks them.
    pub fn translations(&self) -> impl Iterator<Item = (&str, &str)> {
        let mut parts = self.bytes.split('\0').skip(1);
        std::iter::from_fn(move || {
            let lang = parts.next().filter(|lang| !lang.is_empty())?;
            let value = parts.next().unwrap_or_default();
            Some((lang, value))
        })
    }
}

impl std::fmt::Debug for MlStr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut list = f.debug_list();
        list.entry(&self.as_str());
        for translation in self.translations() {
            list.entry(&translation);
        }
        list.finish()
    }
}

/// A string's default text, or none, as lensfun passes an `lfMLstr` to `_lf_strcmp`.
pub(crate) fn text(string: Option<&MlStr>) -> Option<&str> {
    string.map(MlStr::as_str)
}

/// `_lf_strcmp(s1, s2)`: an empty string is no string, and no string sorts first; then the
/// two compare character by character, white space at the start skipped, each run of it
/// read as one space, letters lower-cased, white space at the end ignored. Its sign is what
/// counts; its value is the two characters' difference, as lensfun's is.
pub(crate) fn lf_strcmp(s1: Option<&str>, s2: Option<&str>) -> i32 {
    let (s1, s2) = match (s1.filter(|s| !s.is_empty()), s2.filter(|s| !s.is_empty())) {
        (None, None) => return 0,
        (None, Some(_)) => return -1,
        (Some(_), None) => return 1,
        (Some(s1), Some(s2)) => (s1, s2),
    };
    let mut s1 = Reader::new(s1);
    let mut s2 = Reader::new(s2);
    let mut begin = true;
    loop {
        let c1 = s1.next(begin);
        let c2 = s2.next(begin);
        begin = false;
        if c1 == c2 {
            if c1 == '\0' {
                return 0;
            }
            continue;
        }
        if c2 == '\0' && c1 == ' ' {
            return i32::from(!s1.only_spaces_left());
        }
        if c1 == '\0' && c2 == ' ' {
            return -i32::from(!s2.only_spaces_left());
        }
        return c1 as i32 - c2 as i32;
    }
}

/// One side of `_lf_strcmp`: the characters as it reads them, with a NUL at the end.
struct Reader<'a> {
    rest: std::str::Chars<'a>,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Reader<'a> {
        Reader { rest: text.chars() }
    }

    /// The next character: a run of white space as one space, skipped at the start, and a
    /// letter lower-cased.
    fn next(&mut self, begin: bool) -> char {
        loop {
            let c = self.rest.next().unwrap_or('\0');
            if glib_isspace(c) {
                self.skip_spaces();
                if begin {
                    continue;
                }
                return ' ';
            }
            return glib_tolower(c);
        }
    }

    fn skip_spaces(&mut self) {
        while self.rest.clone().next().is_some_and(glib_isspace) {
            self.rest.next();
        }
    }

    /// Whether nothing but white space is left, after a space was read.
    fn only_spaces_left(&mut self) -> bool {
        self.skip_spaces();
        self.rest.clone().next().is_none()
    }
}

/// GLib's `g_unichar_isspace`: tab, line feed, form feed and carriage return, and every
/// space, line and paragraph separator. Rust's white space is those and the vertical tab
/// and the next-line character, which GLib leaves out.
fn glib_isspace(c: char) -> bool {
    c != '\u{0b}' && c != '\u{85}' && c.is_whitespace()
}

/// GLib's `g_unichar_tolower`, the first character of the full lower case, as GLib takes
/// the first of a special case's characters ("İ" lower-cases to "i").
fn glib_tolower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

#[cfg(test)]
mod tests;
